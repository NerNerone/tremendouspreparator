//! Il circuito della Squadra visto dall'alto a pixel (vista d'insieme): il
//! terreno, alberi e case dell'ambiente del giorno, e i mezzi a pixel in 16 direzioni. La mappa si
//! ridisegna solo quando cambia il riquadro (CircuitView
//! lo dice con `px-map-ping`), il circuito, il gruppo o la luce del giorno.

use super::*;
use prep_px::canvas::Frame;
use prep_px::draw::Cache;
use prep_px::mappa::{car_sprite, Mappa};
use prep_px::sol::{Sky, Sprite};
use prep_px::track::Env;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::collections::HashMap;

/// Pixel logici per pixel della mappa (come la gara a pixel).
const Q: f64 = 2.0;
/// Pixel della mappa al più (costo del disegno, una volta per riquadro).
const CAP: f64 = 260_000.0;
/// Direzioni dei mezzi (una ogni 22,5°).
pub(super) const DIRS: usize = 16;

#[derive(Clone, Copy, PartialEq)]
struct Key {
    ci: usize,
    env: Env,
    sky: Sky,
    scale: u64,
    ppt: u64,
    i0: i64,
    j0: i64,
    cols: usize,
    rows: usize,
}

#[derive(Default)]
pub(super) struct MapState {
    key: Option<Key>,
    mappa: Option<(usize, Env, Sky, u64, Mappa)>,
    /// scala dei mezzi (pixel per unità) e luce, per gli sprite
    car_s: f64,
    sky: Option<Sky>,
    sprites: HashMap<(String, u32, u64), ModelRc<Image>>,
}

fn image_of(sp: &Sprite) -> Image {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(sp.w.max(1) as u32, sp.h.max(1) as u32);
    for (d, v) in buf.make_mut_slice().iter_mut().zip(&sp.px) {
        *d = if *v == 0 {
            Rgba8Pixel::new(0, 0, 0, 0)
        } else {
            Rgba8Pixel::new((v >> 16) as u8, (v >> 8) as u8, *v as u8, 255)
        };
    }
    Image::from_rgba8(buf)
}

/// Pixel dei mezzi e dell'arco sulla mappa a tappe, sempre in luce.
pub(super) fn stage_look(skin: &str, color: u32, v: u64) -> (Vec<Image>, Image, Image) {
    let one = |id: &str, a: f64, s: f64, v: u64| {
        car_sprite(id, color, v, a, s, Sky::Day).map(|sp| image_of(&sp)).unwrap_or_default()
    };
    let skin = prep_px::draw::skin_id(skin);
    let cars = (0..DIRS).map(|k| one(skin, k as f64 * std::f64::consts::TAU / DIRS as f64, 0.62, v)).collect();
    (cars, one("arco", 0.0, 0.4, 0), one("coppa", 0.0, 0.6, 0))
}

impl Ctrl {
    /// CircuitView mostra il circuito: altezza in pixel logici (vista d'insieme) e riquadro visibile
    /// in altezze del circuito (u0, v0)–(u1, v1).
    pub(super) fn map_ping(&mut self, th: f32, u0: f32, v0: f32, u1: f32, v1: f32) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let Some(ci) = self.circuit_shown else { return };
        if th < 10.0 || u1 <= u0 || v1 <= v0 {
            return;
        }
        let env = super::pixel::env_of(ci);
        let sky = super::pixel::sky_now();
        let scale = st.get_track_scale().max(1.0) as f64;
        let mut ppt = th as f64 / Q;
        let area = (u1 - u0) as f64 * (v1 - v0) as f64 * ppt * ppt;
        if area > CAP {
            ppt *= (CAP / area).sqrt();
        }
        let i0 = (u0 as f64 * ppt).floor() as i64;
        let j0 = (v0 as f64 * ppt).floor() as i64;
        let cols = ((u1 as f64 * ppt).ceil() as i64 - i0).max(1) as usize;
        let rows = ((v1 as f64 * ppt).ceil() as i64 - j0).max(1) as usize;
        let key = Key { ci, env, sky, scale: scale.to_bits(), ppt: ppt.to_bits(), i0, j0, cols, rows };
        if self.map.key == Some(key) {
            return;
        }
        self.map.key = Some(key);
        if self.map.mappa.as_ref().is_none_or(|m| (m.0, m.1, m.2, m.3) != (ci, env, sky, scale.to_bits())) {
            let (pts, _) = prep_core::group::track_samples(ci);
            self.map.mappa = Some((ci, env, sky, scale.to_bits(), Mappa::new(env, sky, &pts, scale)));
        }
        let Some((.., m)) = self.map.mappa.as_ref() else { return };
        let (mu0, mv0) = (i0 as f64 / ppt, j0 as f64 / ppt);
        let mut fr = Frame::new(cols, rows);
        m.ground(&mut fr, mu0, mv0, ppt, 0.0);
        m.props(&mut fr, &mut Cache::exact(), mu0, mv0, ppt, 0.0);
        let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(cols as u32, rows as u32);
        for (d, s) in buf.make_mut_slice().iter_mut().zip(&fr.px) {
            let [r, g, b, _] = s.to_le_bytes();
            *d = Rgba8Pixel::new(r, g, b, 255);
        }
        st.set_px_map(Image::from_rgba8(buf));
        st.set_px_map_u0(mu0 as f32);
        st.set_px_map_v0(mv0 as f32);
        st.set_px_map_u1((mu0 + cols as f64 / ppt) as f32);
        st.set_px_map_v1((mv0 + rows as f64 / ppt) as f32);
        // i mezzi alla scala della mappa (in pixel logici: Q per pixel)
        let cs = m.car_scale(ppt);
        st.set_px_map_q((th as f64 / ppt) as f32);
        if cs != self.map.car_s || self.map.sky != Some(sky) {
            self.map.car_s = cs;
            self.map.sky = Some(sky);
            self.map.sprites.clear();
            self.refresh_group();
        }
    }

    /// Le 16 viste dall'alto di un mezzo (vuote finché la mappa non c'è).
    pub(super) fn map_sprites(&mut self, skin: &str, color: u32, v: u64) -> ModelRc<Image> {
        let Some(sky) = self.map.sky else { return ModelRc::default() };
        let skin = prep_px::draw::skin_id(skin);
        let c = color & 0xff_ffff;
        let s = self.map.car_s;
        self.map
            .sprites
            .entry((skin.to_string(), c, v))
            .or_insert_with(|| {
                let v: Vec<Image> = (0..DIRS)
                    .map(|k| {
                        let a = k as f64 * std::f64::consts::TAU / DIRS as f64;
                        car_sprite(skin, c, v, a, s, sky).map(|sp| image_of(&sp)).unwrap_or_default()
                    })
                    .collect();
                ModelRc::new(VecModel::from(v))
            })
            .clone()
    }
}
