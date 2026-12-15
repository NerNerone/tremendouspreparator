//! Il Gran Premio sullo schermo: prepara gli spalti, poi a ogni fotogramma chiede la regia a
//! [`super::gp`] e aggiorna il global `Gp` (righe dei modelli cambiate solo se diverse).

use super::gp::{self, Race, END, GHOSTS};
use super::*;
use crate::{Gp, GpBand, GpCar, GpDot, GpLabel, GpRes, GpTile, M3};
use std::rc::Rc;

/// Cosa mostrare: chi corre (dal primo all'ultimo) e le scritte.
#[derive(Debug, Clone)]
pub(super) struct GpShow {
    pub title: String,
    pub sub: String,
    /// nome, colore, sono io
    pub racers: Vec<(String, u32, bool)>,
    pub res: Vec<GpRes>,
    pub win_kicker: String,
    pub win_name: String,
    pub win_line: String,
}

pub(super) struct GpRun {
    race: Race,
    start: web_time::Instant,
    /// modalità dimostrativa: tempo reale fisso
    at: Option<f32>,
    racers: Vec<(String, u32, bool)>,
    accent: u32,
    cars: Rc<VecModel<GpCar>>,
    under: Rc<VecModel<GpDot>>,
    over: Rc<VecModel<GpDot>>,
    tiles: Rc<VecModel<GpTile>>,
    olas: Rc<VecModel<GpBand>>,
    labels: Rc<VecModel<GpLabel>>,
}

fn col(argb: u32) -> slint::Color {
    slint::Color::from_argb_encoded(argb)
}

/// Aggiorna le righe del modello: cambia solo quelle diverse, quelle in più restano vuote.
fn fill<T: Clone + PartialEq + Default + 'static>(m: &VecModel<T>, v: Vec<T>) {
    while m.row_count() < v.len() {
        m.push(T::default());
    }
    for i in 0..m.row_count() {
        let new = v.get(i).cloned().unwrap_or_default();
        if m.row_data(i).as_ref() != Some(&new) {
            m.set_row_data(i, new);
        }
    }
}

fn dot(d: &gp::Dot) -> GpDot {
    let a = d.a.clamp(0.0, 1.0);
    let alpha = ((d.color >> 24) as f32 * a) as u32;
    GpDot { x: d.x, y: d.y, w: d.w, h: d.h, r: d.r, rot: d.rot, color: col((d.color & 0xffffff) | (alpha << 24)) }
}

impl Ctrl {
    /// Parte la gara: spalti col colore dell'accento, poi un fotogramma ogni 16 ms.
    pub(super) fn gp_start(&mut self, show: GpShow) {
        let ui = self.ui();
        let g = ui.global::<Gp>();
        let accent = ui.global::<M3>().get_primary().as_argb_encoded() & 0xffffff;
        let scale = (ui.window().scale_factor() * 1.2).clamp(1.0, 2.0);
        for (top, calm, cheer, mono) in [(true, 0, 1, 2), (false, 3, 4, 5)] {
            let a = super::stands::tile(top, false, accent, scale);
            let b = super::stands::tile(top, true, accent, scale);
            let m = super::stands::mono(&a);
            let imgs = [super::stands::image(&a), super::stands::image(&b), super::stands::image(&m)];
            let _ = (calm, cheer, mono);
            if top {
                g.set_top_calm(imgs[0].clone());
                g.set_top_cheer(imgs[1].clone());
                g.set_top_mono(imgs[2].clone());
            } else {
                g.set_bot_calm(imgs[0].clone());
                g.set_bot_cheer(imgs[1].clone());
                g.set_bot_mono(imgs[2].clone());
            }
        }
        let run = GpRun {
            race: Race::new(show.racers.len()),
            start: web_time::Instant::now(),
            at: None,
            racers: show.racers,
            accent,
            cars: Rc::new(VecModel::default()),
            under: Rc::new(VecModel::default()),
            over: Rc::new(VecModel::default()),
            tiles: Rc::new(VecModel::default()),
            olas: Rc::new(VecModel::default()),
            labels: Rc::new(VecModel::default()),
        };
        g.set_cars(run.cars.clone().into());
        g.set_under(run.under.clone().into());
        g.set_over(run.over.clone().into());
        g.set_tiles(run.tiles.clone().into());
        g.set_olas(run.olas.clone().into());
        g.set_labels(run.labels.clone().into());
        g.set_title(ss(show.title));
        g.set_sub(ss(show.sub));
        g.set_win_kicker(ss(show.win_kicker));
        g.set_win_name(ss(show.win_name));
        g.set_win_line(ss(show.win_line));
        g.set_res(model(show.res));
        g.set_wait(1.0);
        // animazioni ridotte: subito l'arrivo con la classifica
        let reduce = ui.global::<AppState>().get_reduce_motion();
        self.gp_run = Some(run);
        if reduce {
            if let Some(r) = self.gp_run.as_mut() {
                r.at = Some(r.race.real_end());
            }
        }
        self.gp_tick();
        g.set_visible(true);
        if !reduce {
            self.gp_timer
                .start(TimerMode::Repeated, std::time::Duration::from_millis(16), || with_ctrl(|c| c.gp_tick()));
        }
    }

    /// Modalità dimostrativa: ferma la gara al tempo della scena `t` (senza: a metà del foto
    /// finish).
    #[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn gp_hold(&mut self, t: Option<f32>) {
        if let Some(r) = self.gp_run.as_mut() {
            r.at = Some(match t {
                Some(t) => r.race.real_of(t),
                None => r.race.real_of(gp::FIN) + 0.45,
            });
        }
        self.gp_timer.stop();
        self.gp_tick();
    }

    fn gp_tick(&mut self) {
        let ui = self.ui();
        let Some(run) = self.gp_run.as_ref() else {
            self.gp_timer.stop();
            return;
        };
        let size = ui.window().size().to_logical(ui.window().scale_factor());
        let (w, h) = (size.width.max(1.0), size.height.max(1.0));
        let r = run.at.unwrap_or_else(|| run.start.elapsed().as_secs_f32());
        let (t, fz) = run.race.warp(r);
        let t = t.min(END);
        let f = run.race.frame(t, fz, w, h);
        let g = ui.global::<Gp>();
        let mono = f.mono;
        let c = |x: u32| col(if mono { gp::mono(x) } else { x });
        fill(&run.tiles, f.tiles.iter().map(|&(x, y, w, h, top)| GpTile { x, y, w, h, top }).collect());
        fill(&run.olas, f.olas.iter().map(|&(x, w)| GpBand { x, w }).collect());
        fill(&run.under, f.under.iter().map(dot).collect());
        fill(&run.over, f.over.iter().map(dot).collect());
        let cars = f
            .cars
            .iter()
            .enumerate()
            .map(|(i, cf)| {
                let (name, color, me) = run.racers.get(i / (GHOSTS + 1)).cloned().unwrap_or_default();
                let ghost = i % (GHOSTS + 1) != GHOSTS;
                GpCar {
                    x: cf.x,
                    y: cf.y,
                    rot: cf.rot,
                    s: cf.s,
                    a: cf.a,
                    color: c(color | 0xff000000),
                    flame: cf.flame,
                    chute: cf.chute,
                    zap: cf.zap,
                    gold: cf.gold,
                    ghost,
                    name: if ghost { SharedString::new() } else { ss(name) },
                    pill: if ghost { 0.0 } else { cf.pill },
                    pill_bg: if me { c(0xff000000 | run.accent) } else { col(0xcc0a0e1c) },
                    py: cf.py,
                    big: cf.big,
                }
            })
            .collect();
        fill(&run.cars, cars);
        fill(
            &run.labels,
            f.labels
                .iter()
                .map(|l| GpLabel {
                    x: l.x,
                    y: l.y,
                    text: ss(l.text),
                    a: l.a,
                    kind: if l.text.starts_with('+') { 0 } else { 1 },
                })
                .collect(),
        );
        g.set_hype(f.hype);
        g.set_bounce(f.bounce);
        g.set_mono(mono);
        g.set_road_y(f.road_y);
        g.set_road_h(f.road_h);
        g.set_bolt(ss(f.bolt.unwrap_or_default()));
        g.set_flash(col(f.flash.0));
        g.set_flash_a(f.flash.1);
        g.set_lights(f.lights);
        g.set_lights_a(f.lights_a);
        g.set_via_a(f.via.0);
        g.set_via_s(f.via.1.max(0.1));
        g.set_fin_x(f.finish_label.0);
        g.set_fin_y(f.finish_label.1);
        g.set_fin_a(f.finish_label.2);
        g.set_slam_a(f.slam.0);
        g.set_slam_s(f.slam.1.max(0.1));
        g.set_bars(f.bars);
        g.set_title_a(f.title_a);
        g.set_res_a(f.res_a);
        g.set_wait(1.0 - (r / run.race.r_go).clamp(0.0, 1.0));
        if t >= END && r >= run.race.r_go {
            self.gp_timer.stop();
        }
    }

    /// «Continua»: via la gara (e le immagini degli spalti), avanti con quello che resta.
    pub(super) fn gp_continue(&mut self) {
        self.gp_timer.stop();
        self.gp_run = None;
        let ui = self.ui();
        let g = ui.global::<Gp>();
        g.set_visible(false);
        for set in [
            Gp::set_top_calm,
            Gp::set_top_cheer,
            Gp::set_top_mono,
            Gp::set_bot_calm,
            Gp::set_bot_cheer,
            Gp::set_bot_mono,
        ] {
            set(&g, slint::Image::default());
        }
        self.podium_next();
    }
}
