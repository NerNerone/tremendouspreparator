//! Il palco del profilo di un compagno: il suo pilota in piedi accanto al suo mezzo, sul circuito
//! del giorno. La cinepresa gira attorno a loro, si avvicina a uno dei due, o li guarda correre.

use crate::canvas::Frame;
use crate::draw::{draw_all, prop_items, skin_item, Cache, SkinOpt};
use crate::models::{abiti, model};
use crate::scene::{background, Camera, World};
use crate::sol::{render, Sky};
use crate::track::Env;

/// Dove si mettono, lungo il circuito.
const STRADA: f64 = 1250.0;
/// Da dove si guarda all'inizio, e i limiti dell'inclinazione.
pub const AZ0: f64 = -42.0 * std::f64::consts::PI / 180.0;
pub const EL0: f64 = 0.2;
pub const EL: (f64, f64) = (0.08, 1.05);
/// Unità al secondo quando corrono.
const PASSO: f64 = 150.0;
const PILOTA: &str = "carletto";
/// Il pilota in piedi con un braccio che saluta.
const SALUTA: u64 = abiti::IN_PIEDI | 2 << 61;

/// Chi si guarda: mezzo, colore, abiti (variante) e quanto è grande il mezzo visto di tre quarti.
#[derive(Clone, Copy, PartialEq)]
pub struct Chi {
    pub skin: &'static str,
    pub c: u32,
    pub v: u64,
    dietro: f64,
    davanti: f64,
    alto: f64,
}

impl Chi {
    pub fn new(skin: &'static str, c: u32, v: u64) -> Chi {
        let m = model(skin).map(|m| render(&m(c, 0, v | abiti::IN_PIEDI | 1), -AZ0, 0.22, 1.0, Sky::Day));
        let (l, r, up) = m.map_or((40.0, 40.0, 40.0), |s| (s.ox as f64, s.w as f64 - s.ox as f64, s.oy as f64));
        Chi { skin, c, v, dietro: l.max(1.0), davanti: r.max(1.0), alto: up.max(1.0) }
    }
    /// Chi corre a piedi non ha un mezzo accanto.
    fn solo(&self) -> bool {
        self.skin == PILOTA
    }
    /// Quanto ingrandire e dove stanno mezzo e pilota (avanti, di lato), su un palco `w`×`h`.
    fn posti(&self, w: f64, h: f64) -> (f64, [f64; 2], [f64; 2]) {
        let gap = 15.0 + self.dietro * 0.86;
        let z = 3f64.min((w - 52.0) / (gap + 13.0 + self.davanti)).min((h - 118.0) / self.alto.max(68.0));
        let cx = (gap + self.davanti - 13.0) / 2.0;
        let (s, k) = AZ0.sin_cos();
        let p = |x: f64, y: f64| [-s * x + k * y, k * x + s * y];
        (z, p(gap - cx, -4.0), if self.solo() { [0.0; 2] } else { p(-cx, 10.0) })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fuoco {
    #[default]
    Tutti,
    Pilota,
    Mezzo,
}

/// Dove guarda la cinepresa: ingrandimento, punto (avanti, di lato), quota e spostamento in basso.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mira {
    pub z: f64,
    pub c: [f64; 2],
    pub tz: f64,
    pub sy: f64,
}

impl Mira {
    pub fn new(chi: &Chi, w: f64, h: f64, fuoco: Fuoco, corre: bool) -> Mira {
        let (z, pm, pp) = chi.posti(w, h);
        let lungo = chi.dietro + chi.davanti;
        let m = |z: f64, c, tz, sy| Mira { z: z.max(0.3), c, tz, sy };
        if corre {
            return m(
                2.4f64.min((w - 90.0) / lungo).min((h - 120.0) / (chi.alto + 16.0).max(60.0)),
                [0.0; 2],
                22.0,
                h * 0.14,
            );
        }
        match fuoco {
            Fuoco::Pilota => m(4f64.min(h / 88.0), pp, 28.0, h * 0.02),
            Fuoco::Mezzo => m(3.6f64.min((w - 40.0) / lungo).min((h - 90.0) / chi.alto), pm, chi.alto * 0.42, h * 0.02),
            Fuoco::Tutti => m(z, [0.0; 2], 22.0, h * 0.12),
        }
    }
    /// A metà strada verso `b` (`k` da 0 a 1).
    pub fn verso(self, b: Mira, k: f64) -> Mira {
        let l = |a: f64, b: f64| a + (b - a) * k;
        Mira {
            z: l(self.z, b.z),
            c: [l(self.c[0], b.c[0]), l(self.c[1], b.c[1])],
            tz: l(self.tz, b.tz),
            sy: l(self.sy, b.sy),
        }
    }
}

/// Un quadro: misura in punti, pixel per punto, cinepresa e momento.
#[derive(Clone, Copy)]
pub struct Quadro {
    pub w: f64,
    pub h: f64,
    pub k: f64,
    pub az: f64,
    pub el: f64,
    pub mira: Mira,
    /// fotogramma: 24 al secondo di corsa, 6 in posa
    pub f: u32,
    /// velocità dell'andatura rispetto ai fotogrammi, di corsa
    pub passo: f64,
    pub corre: bool,
    pub saluta: bool,
    /// collegato: il mezzo fermo respira
    pub vivo: bool,
}

/// Riquadro di una figura sullo schermo, in punti: x0, y0, x1, y1.
pub type Riquadro = [f64; 4];

pub struct Palco {
    env: Env,
    sky: Sky,
    world: World,
    cache: Cache,
    pub frame: Frame,
    /// lo sfondo, finché la cinepresa sta ferma
    fondo: Option<([u64; 9], Vec<u32>)>,
    pub pilota: Option<Riquadro>,
    pub mezzo: Option<Riquadro>,
}

impl Palco {
    pub fn new(env: Env, sky: Sky) -> Palco {
        Palco {
            env,
            sky,
            world: World::new(env, sky),
            cache: Cache::new(usize::MAX, 24 << 20),
            frame: Frame::new(1, 1),
            fondo: None,
            pilota: None,
            mezzo: None,
        }
    }
    pub fn uguale(&self, env: Env, sky: Sky) -> bool {
        self.env == env && self.sky == sky
    }

    pub fn disegna(&mut self, chi: &Chi, q: &Quadro) {
        let (w, h) = (((q.w * q.k).ceil() as usize).max(1), ((q.h * q.k).ceil() as usize).max(1));
        let m = q.mira;
        let zoom = m.z * q.k;
        let t = q.f as f64 / 24.0;
        let cs = if q.corre { (STRADA + t * PASSO).rem_euclid(self.world.t.l) } else { STRADA };
        let p = self.world.t.pt(cs + m.c[0], m.c[1]);
        let f = w as f64 * 1.6;
        let cam = Camera::new(p.x, p.y, m.tz, p.h, f / zoom, f, w, h, q.az, q.el, 0.0, Some((0.0, m.sy * q.k)));
        self.frame.resize(w, h);
        self.cache.begin_frame();
        let key = [w as f64, h as f64, cs + m.c[0], m.c[1], m.tz, q.az, q.el, zoom, m.sy].map(f64::to_bits);
        match &self.fondo {
            Some((k, px)) if *k == key => self.frame.px.copy_from_slice(px),
            _ => {
                background(&self.world, &mut self.frame.px, &cam, t);
                let mut it = vec![];
                prop_items(&self.world, &cam, &mut it, t);
                // niente alberi tra chi guarda e chi è in posa: lo sfondo sta tutto dietro
                it.retain(|i| i.d > f / zoom + 40.0);
                draw_all(&mut self.frame, &self.world, &cam, &mut self.cache, &mut it, t);
                self.fondo = (!q.corre).then(|| (key, self.frame.px.clone()));
            }
        }
        // chi è in posa resta in piena luce, coi colori veri dei vestiti
        self.world.sky = Sky::Day;
        let (_, pm, pp) = chi.posti(q.w, q.h);
        let lento = q.f / 2 % 8;
        let mut it = vec![];
        let mut metti = |skin, at: [f64; 2], yaw, v, fr, tag| {
            let g = self.world.t.pt(cs + at[0], at[1]);
            let o = SkinOpt {
                skin,
                c: chi.c,
                i: tag,
                yaw,
                v,
                tag,
                big: true,
                s: Some(zoom),
                fr: Some(fr),
                ..Default::default()
            };
            it.extend(skin_item(&cam, g.x, g.y, 0.0, g.h, o));
        };
        if q.corre {
            metti(chi.skin, [0.0; 2], 0.0, chi.v, (q.f as f64 * q.passo / 24.0) as u32 % 8, 1);
        } else {
            let (posa, fr) = if q.saluta { (SALUTA, q.f % 8) } else { (abiti::IN_PIEDI, lento) };
            metti(PILOTA, pp, AZ0 + 0.2, chi.v | posa, fr, 2);
            if !chi.solo() {
                metti(chi.skin, pm, 0.0, chi.v | abiti::IN_PIEDI | 1, if q.vivo { lento } else { 0 }, 1);
            }
        }
        let fatti = draw_all(&mut self.frame, &self.world, &cam, &mut self.cache, &mut it, t);
        self.world.sky = self.sky;
        let dove = |tag: u32| {
            fatti.iter().find(|d| d.tag == tag).map(|d| {
                let b = d.bounds();
                [b.0, b.1, b.2, b.3].map(|v| v as f64 / q.k)
            })
        };
        (self.mezzo, self.pilota) = (dove(1), dove(2));
    }

    /// Chi c'è sotto il dito (in punti): il pilota sta davanti.
    pub fn tocco(&self, x: f64, y: f64) -> Fuoco {
        let su = |r: &Option<Riquadro>| r.is_some_and(|r| x > r[0] && x < r[2] && y > r[1] && y < r[3] + 14.0);
        if su(&self.pilota) {
            Fuoco::Pilota
        } else if su(&self.mezzo) {
            Fuoco::Mezzo
        } else {
            Fuoco::Tutti
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SKINS;

    fn quadro(chi: &Chi, corre: bool, fuoco: Fuoco) -> Quadro {
        let mira = Mira::new(chi, 360.0, 300.0, fuoco, corre);
        Quadro { w: 360.0, h: 300.0, k: 1.0, az: AZ0, el: EL0, mira, f: 0, passo: 8.0, corre, saluta: true, vivo: true }
    }

    #[test]
    fn pilota_e_mezzo_stanno_sul_palco_uno_accanto_all_altro() {
        let mut p = Palco::new(Env::ALL[0], Sky::Night);
        for skin in SKINS {
            let chi = Chi::new(skin, 0xe53935, 0);
            p.disegna(&chi, &quadro(&chi, false, Fuoco::Tutti));
            let a = p.pilota.unwrap();
            assert!(a[0] >= -1.0 && a[2] <= 361.0 && a[1] >= 0.0 && a[3] <= 300.0, "{skin} pilota {a:?}");
            assert_eq!(p.tocco((a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0), Fuoco::Pilota, "{skin}");
            let Some(b) = p.mezzo else {
                assert_eq!(skin, PILOTA);
                continue;
            };
            assert!(b[0] >= -1.0 && b[2] <= 361.0 && b[1] >= 0.0 && b[3] <= 300.0, "{skin} mezzo {b:?}");
            assert!((a[0] + a[2]) < (b[0] + b[2]), "{skin}: il pilota sta a sinistra");
        }
        assert_eq!(p.tocco(2.0, 2.0), Fuoco::Tutti);
    }

    #[test]
    fn di_corsa_c_e_solo_il_mezzo_e_lo_sfondo_fermo_si_riusa() {
        let mut p = Palco::new(Env::ALL[1], Sky::Day);
        let chi = Chi::new("monoposto", 0x15a0a6, 0);
        p.disegna(&chi, &quadro(&chi, false, Fuoco::Mezzo));
        assert!(p.fondo.is_some());
        let prima = p.frame.px.clone();
        p.disegna(&chi, &quadro(&chi, false, Fuoco::Mezzo));
        assert_eq!(prima, p.frame.px);
        p.disegna(&chi, &quadro(&chi, true, Fuoco::Tutti));
        assert!(p.pilota.is_none() && p.mezzo.is_some() && p.fondo.is_none());
    }
}
