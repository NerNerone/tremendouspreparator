//! Il circuito della squadra visto dall'alto, a pixel: lo stesso mondo della gara (terreno,
//! asfalto, cordoli, alberi, case dell'ambiente del giorno) steso sotto il tracciato disegnato
//! dall'app. Il terreno è visto dritto dall'alto, così combacia con la strada dell'app; alberi,
//! case e mezzi sono in piedi, visti di tre quarti come nel resto della vista a pixel.
//!
//! Coordinate: il circuito arriva in altezze del circuito (x verso destra, y verso il basso, come
//! `prep_core::group::track_samples`); nel mondo della gara y va verso l'alto, quindi si ribalta.

use crate::canvas::Frame;
use crate::draw::{draw_all, skin_item, solid_sprite, Cache, Item, SkinOpt};
use crate::js::modp;
use crate::models::model;
use crate::scene::{floor, h2, Camera, Proj, World};
use crate::sol::{render, Sky, Sprite, PI};
use crate::track::{half_width, props, Env, Gen, Kind, Prop, PropGrid, Track};

/// Larghezza della strada in altezze del circuito, con un solo membro (come in `group.slint`:
/// `sw = TH * 0.13 / sqrt(scale)`).
pub const SW: f64 = 0.13;
/// Da dove si guardano alberi, case e mezzi (sopra l'orizzonte).
pub const EL: f64 = 55.0 * PI / 180.0;
/// Alberi e case un po' più grandi del vero, come nelle mappe disegnate a mano.
const PROP_K: f64 = 1.5;

/// Il circuito pronto da disegnare.
pub struct Mappa {
    pub world: World,
    /// unità della pista per altezza del circuito
    pub u: f64,
    /// il lato sinistro della marcia è dentro l'anello
    left_in: bool,
}

/// Dove sta il circuito nel riquadro (come `TH` e `m-u0`, `m-v0` di CircuitView in `group.slint`): altezza
/// del circuito in pixel logici e angolo in alto a sinistra del riquadro in altezze del circuito.
/// La strada sta fra le etichette in alto (fino a 36 px) e «Segui/Circuito» in basso (da 44 px dal
/// fondo); attorno c'è posto per la prima fila di piazzole (0,235 altezze oltre il tracciato).
pub fn fit(w: f64, h: f64, aspect: f64) -> (f64, f64, f64) {
    let th = ((w - 36.0) / (aspect + 0.47)).min(((h - 94.0) / 1.15).max(h * 0.35));
    (th, aspect / 2.0 - w / 2.0 / th, 0.5 - (h / 2.0 - 3.0) / th)
}

impl Mappa {
    /// `pts`: il tracciato in altezze (vedi sopra), chiuso; `scale` come `circuit_scale`.
    pub fn new(env: Env, sky: Sky, pts: &[(f64, f64)], scale: f64) -> Mappa {
        let hw = half_width(env);
        // la carreggiata del mondo (2 hw) è larga quanto la strada dell'app
        let u = 2.0 * hw * scale.max(1.0).sqrt() / SW;
        let tp: Vec<[f64; 2]> = pts.iter().map(|&(x, y)| [x * u, -y * u]).collect();
        let t = Track::from_loop(&tp, hw);
        let mut ps = props(env, &t);
        // niente sopra la strada o troppo vicino (qui si fermano i mezzi al pit stop), né cartelli e
        // guardrail, che dall'alto non si leggono
        let keep = 2.4 * hw + 0.12 * u;
        ps.retain(|p| {
            matches!(p.k, Kind::Solid { .. } | Kind::Gen { .. })
                && t.query(p.x, p.y).is_none_or(|(qd, _)| qd.abs() > keep)
        });
        // l'autostrada e il circuito hanno pochi alberi lontani: un bosco rado intorno
        if matches!(env, Env::Autostrada | Env::Circuito) {
            let (x0, x1) = t.sx.iter().fold((f64::MAX, f64::MIN), |a, &v| (a.0.min(v), a.1.max(v)));
            let (y0, y1) = t.sy.iter().fold((f64::MAX, f64::MIN), |a, &v| (a.0.min(v), a.1.max(v)));
            let step = 0.11 * u;
            let (mut gx, mut k) = (x0 - 0.9 * u, 0u32);
            while gx < x1 + 0.9 * u {
                let mut gy = y0 - 0.7 * u;
                while gy < y1 + 0.7 * u {
                    k += 1;
                    let r = h2(gx / step, gy / step);
                    let (x, y) = (gx + (h2(r * 97.0, 1.0) - 0.5) * step, gy + (h2(r * 31.0, 2.0) - 0.5) * step);
                    if r > 0.62 && t.query(x, y).is_none_or(|(qd, _)| qd.abs() > keep * 1.15) {
                        let g = if h2(r * 7.0, 3.0) > 0.5 { Gen::Pine } else { Gen::Tree };
                        let hgt = 70.0 + h2(r * 5.0, 4.0) * 50.0;
                        ps.push(Prop { x, y, h: 0.0, s: k as f64, d: keep * 2.0, k: Kind::Gen { g, hgt, u: None } });
                    }
                    gy += step;
                }
                gx += step;
            }
        }
        let grid = PropGrid::new(&ps);
        // area con segno: positiva se si gira in senso antiorario, con l'interno a sinistra
        let k = t.ns;
        let left_in = (0..k).map(|i| t.sx[i] * t.sy[(i + 1) % k] - t.sx[(i + 1) % k] * t.sy[i]).sum::<f64>() > 0.0;
        Mappa { world: World { env, sky, night: sky == Sky::Night, t, props: ps, grid, traffic: vec![] }, u, left_in }
    }

    /// Il punto del mondo che cade nel pixel (i, j) del riquadro che parte da (u0, v0) altezze,
    /// con `ppt` pixel per altezza.
    fn at(&self, u0: f64, v0: f64, ppt: f64, i: f64, j: f64) -> (f64, f64) {
        ((u0 + i / ppt) * self.u, -(v0 + j / ppt) * self.u)
    }

    /// Il terreno nel quadro: pixel `abgr`, dal punto (u0, v0) altezze, `ppt` pixel per altezza.
    pub fn ground(&self, fr: &mut Frame, u0: f64, v0: f64, ppt: f64, t: f64) {
        let w_ = &self.world;
        let (tr, env, hw) = (&w_.t, w_.env, w_.t.hw);
        let upp = self.u / ppt;
        let q2 = 2f64.powf(upp.log2().round()).max(1.0);
        let (w, h) = (fr.w, fr.h);
        let mut xs: Vec<f64> = vec![];
        let mut last = (u32::MAX, 0u32);
        let far = |d: f64, x: f64, y: f64| {
            let nz = h2((x / q2).floor(), (y / q2).floor());
            floor(env, tr, Some((d, 0.0)), x, y, upp, nz, w_.night, t)
        };
        for j in 0..h {
            let (_, y) = self.at(u0, v0, ppt, 0.0, j as f64 + 0.5);
            crossings(tr, y, &mut xs);
            for i in 0..w {
                let (x, _) = self.at(u0, v0, ppt, i as f64 + 0.5, 0.0);
                let q = tr.query(x, y);
                let col = match q {
                    // niente corsia d'emergenza né altra carreggiata dell'autostrada: larghe più della
                    // strada, riempirebbero il disegno
                    Some((qd, _)) if env == Env::Autostrada && qd.abs() > hw + upp * 0.5 => far(1e4, x, y),
                    Some((qd, qs)) => {
                        let ad = qd.abs();
                        let m = modp(qs + upp, tr.l);
                        if ad < hw && m < 2.0 * upp {
                            // traguardo a scacchi, due pixel
                            if ((m / upp).floor() as i64 + (qd / upp).floor() as i64) & 1 == 0 {
                                0xf4f6f8
                            } else {
                                0x15171c
                            }
                        } else if (ad - hw).abs() < upp * 0.5 {
                            edge(env, qs, upp)
                        } else if ad < upp * 0.5 && matches!(env, Env::Natura | Env::Mare) && modp(qs, 60.0) < 30.0 {
                            0xf2f0e6
                        } else {
                            let nz = h2((x / q2).floor(), (y / q2).floor());
                            floor(env, tr, Some((qd, qs)), x, y, upp, nz, w_.night, t)
                        }
                    }
                    None => {
                        // lontano dalla strada: dentro o fuori dall'anello (il mare sta da una parte)
                        let n = xs.iter().filter(|&&c| c < x).count();
                        far(if (n % 2 == 1) == self.left_in { 1e4 } else { -1e4 }, x, y)
                    }
                };
                if col != last.0 {
                    last = (col, w_.ti(col));
                }
                fr.px[j * w + i] = last.1;
            }
        }
    }

    /// Una cinepresa lontanissima a sud e in alto: per gli sprite conta solo da dove guarda.
    fn cam(&self, fr: &Frame) -> Camera {
        Camera::new(0.0, 0.0, 0.0, 0.0, 1e7, 1.0, fr.w, fr.h, -PI / 2.0, EL, 0.0, None)
    }

    /// Alberi e case nel quadro (dopo il terreno).
    pub fn props(&self, fr: &mut Frame, cache: &mut Cache, u0: f64, v0: f64, ppt: f64, t: f64) {
        let mut items = vec![];
        let cam = self.cam(fr);
        self.prop_items(fr, &cam, cache, u0, v0, ppt, &mut items);
        draw_all(fr, &self.world, &cam, cache, &mut items, t);
    }

    /// Gli oggetti di scena nel riquadro, già al loro posto. Le case che coprirebbero la strada
    /// restano fuori: gli sprite esistono solo a certe scale, e sulle mappe piccole sono più grandi del
    /// posto fra due rami.
    #[allow(clippy::too_many_arguments)]
    fn prop_items(
        &self,
        fr: &Frame,
        cam: &Camera,
        cache: &mut Cache,
        u0: f64,
        v0: f64,
        ppt: f64,
        items: &mut Vec<Item>,
    ) {
        let s = ppt / self.u * PROP_K;
        for (i, o) in self.world.props.iter().enumerate() {
            let x = (o.x / self.u - u0) * ppt;
            let y = (-o.y / self.u - v0) * ppt;
            if x < -40.0 || y < -4.0 || x > fr.w as f64 + 40.0 || y > fr.h as f64 + 60.0 {
                continue;
            }
            let p = Proj { x, y, s, d: 1e6 - y };
            if let Some((spr, sx, sy)) = solid_sprite(&self.world, cam, cache, i as u32, &p) {
                // (con un pixel di margine: il bordo)
                let (t, upp) = (&self.world.t, self.u / ppt);
                let on_road = spr.px.iter().enumerate().filter(|(_, &c)| c != 0).any(|(q, _)| {
                    let (dx, dy) = ((q % spr.w) as i64, (q / spr.w) as i64);
                    let (wx, wy) = self.at(u0, v0, ppt, (sx + dx) as f64 + 0.5, (sy + dy) as f64 + 0.5);
                    t.query(wx, wy).is_some_and(|(qd, _)| qd.abs() < t.hw + upp)
                });
                if on_road {
                    continue;
                }
            }
            items.push(Item::prop(i as u32, p));
        }
    }

    /// Un mezzo nel riquadro: a (x, y) pixel, muso verso `a` (radianti sullo schermo, y in basso).
    #[allow(clippy::too_many_arguments)]
    pub fn car_item(
        &self,
        fr: &Frame,
        x: f64,
        y: f64,
        a: f64,
        skin: &'static str,
        c: u32,
        s: f64,
        i: u32,
    ) -> Option<Item> {
        let cam = self.cam(fr);
        let o =
            SkinOpt { skin, c, i, s: Some(s), fr: Some(0), at: Some((x, y)), gat: Some((x, y)), ..Default::default() };
        let mut it = skin_item(&cam, 0.0, 0.0, 0.0, -a, o)?;
        it.d = 1e6 - y;
        Some(it)
    }

    /// Scala (pixel per unità) dei mezzi: lunghi 0,8 della strada, mai meno di 7 pixel (come
    /// `k` di RaceView in `group.slint`).
    pub fn car_scale(&self, ppt: f64) -> f64 {
        let road = 2.0 * self.world.t.hw * ppt / self.u;
        (road * 0.8).max(7.0) / CAR_LEN
    }
}

/// Lunghezza di un mezzo tipico (unità del modello).
const CAR_LEN: f64 = 44.0;

/// Il bordo della strada, largo un pixel: cordoli bianchi e rossi in circuito, linea bianca o
/// marciapiede altrove.
fn edge(env: Env, qs: f64, upp: f64) -> u32 {
    match env {
        Env::Circuito => {
            if ((qs / (2.0 * upp)).floor() as i64) & 1 != 0 {
                0xe53935
            } else {
                0xf4f6f8
            }
        }
        Env::Centro => 0xc8c2b4,
        _ => 0xf2f0e6,
    }
}

/// Dove la riga orizzontale a quota `y` taglia il tracciato.
fn crossings(t: &Track, y: f64, out: &mut Vec<f64>) {
    out.clear();
    let n = t.ns;
    for k in 0..n {
        let (x0, y0, x1, y1) = (t.sx[k], t.sy[k], t.sx[(k + 1) % n], t.sy[(k + 1) % n]);
        if (y0 > y) != (y1 > y) {
            out.push(x0 + (y - y0) / (y1 - y0) * (x1 - x0));
        }
    }
}

/// Un mezzo visto dall'alto con il muso verso `a` (radianti sullo schermo, y in basso), in un
/// riquadro quadrato (abiti nella variante `v`) con il centro del mezzo al centro: l'app lo posa sulla strada senza ruotarlo.
pub fn car_sprite(skin: &str, c: u32, v: u64, a: f64, s: f64, sky: Sky) -> Option<Sprite> {
    let m = model(skin)?;
    // la cinepresa sta a sud (in basso sullo schermo): azimut del modello visto da lì
    let az = -PI / 2.0 + a;
    let sp = render(&m(c, 0, v), az, EL, s, sky);
    let (ox, oy) = (sp.ox as i64, sp.oy as i64);
    let r = ox.max(sp.w as i64 - ox).max(oy).max(sp.h as i64 - oy).max(0) as usize;
    let n = 2 * r + 1;
    let (dx, dy) = (r as i64 - ox, r as i64 - oy);
    let mut px = vec![0; n * n];
    let mut up = vec![0; n * n];
    for y in 0..sp.h {
        for x in 0..sp.w {
            let (X, Y) = (x as i64 + dx, y as i64 + dy);
            if X >= 0 && Y >= 0 && (X as usize) < n && (Y as usize) < n {
                px[Y as usize * n + X as usize] = sp.px[y * sp.w + x];
                up[Y as usize * n + X as usize] = sp.up[y * sp.w + x];
            }
        }
    }
    Some(Sprite { w: n, h: n, ox: r as i32, oy: r as i32, px, up })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ovale() -> Vec<(f64, f64)> {
        (0..200)
            .map(|i| {
                let a = i as f64 / 200.0 * 2.0 * PI;
                (1.2 + 1.1 * a.cos(), 0.5 + 0.45 * a.sin())
            })
            .collect()
    }

    #[test]
    fn strada_sotto_il_tracciato() {
        // il tracciato dell'app cade sull'asfalto della mappa, il centro dell'ovale no; la strada
        // è larga quanto quella dell'app
        for env in Env::ALL {
            let m = Mappa::new(env, Sky::Day, &ovale(), 1.0);
            let (hw, t) = (m.world.t.hw, &m.world.t);
            for &(x, y) in &ovale() {
                let qd = t.query(x * m.u, -y * m.u).map_or(1e9, |q| q.0.abs());
                assert!(qd < hw * 0.1, "{env:?} ({x},{y}) lontano dal centro della strada: {qd}");
            }
            assert!(t.query(1.2 * m.u, -0.5 * m.u).is_none_or(|q| q.0.abs() > hw));
            assert!((2.0 * hw / m.u - SW).abs() < 1e-9);
            let mut fr = Frame::new(200, 90);
            m.ground(&mut fr, 0.0, 0.0, 80.0, 0.0);
            assert!(fr.px.iter().all(|&p| p != 0));
        }
    }

    #[test]
    fn mezzo_centrato() {
        for a in [0.0, 1.0, 2.5, -2.0] {
            let sp = car_sprite("mono", 0xe53935, 0, a, 0.4, Sky::Day).unwrap();
            assert_eq!(sp.w, sp.h);
            assert_eq!(sp.ox as usize * 2 + 1, sp.w);
            assert!(sp.px.iter().any(|&p| p != 0));
        }
    }
}
