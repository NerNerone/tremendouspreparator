//! Le premiazioni sullo schermo: a ogni quadro il motore ([`prep_px::vittoria`]) disegna la scena
//! (avviso di ieri, podio della settimana, Gran Premio del mese); testi e pulsanti sono in
//! `ui/podium.slint`, che legge il global `Festa`.

use super::*;
use crate::{Festa, FestaPunto};
use prep_px::vittoria::{self, Chi, Genere};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Pixel del quadro al più: 200×430 su un telefono, come nei mockup.
const CAP: f64 = 90_000.0;
/// L'avviso scende dall'alto: la scena comincia quando è quasi arrivato (secondi).
const SCENDE: f64 = 0.35;

pub(super) struct Run {
    genere: Genere,
    f: vittoria::Festa,
    /// al posto della scena del motore: il volo dello study day
    volo: Option<Box<super::volo::Volo>>,
    /// tempo della scena: va avanti coi quadri, così con l'app in sottofondo o un telefono lento
    /// non si salta niente
    t: f64,
    last: Option<Instant>,
    /// ferma a questo tempo (animazioni ridotte, dimostrazione), e la misura già disegnata
    at: Option<f64>,
    drawn: Option<(usize, usize, i32)>,
    /// regolatore: pixel più grossi se un quadro costa troppo
    extra: u32,
    avg: f64,
    n: u32,
}

/// Misure dell'avviso di ieri: larghezza e altezza della scena in cima alla scheda.
fn avviso(win: f64) -> (f64, f64) {
    let w = (win - 20.0).clamp(1.0, 480.0);
    (w, (w * 84.0 / 190.0).round())
}

impl Ctrl {
    /// `volo`: al posto della scena del genere, quella dello study day.
    pub(super) fn festa_start(&mut self, genere: Genere, chi: Vec<Chi>, volo: Option<super::volo::Volo>) {
        let mut f = vittoria::Festa::new(genere, chi);
        let ui = self.ui();
        let g = ui.global::<Festa>();
        let (vince, classifica) = if genere == Genere::Mese { f.tempi() } else { (0.0, 0.0) };
        g.set_gp_win_at(vince as f32);
        g.set_gp_res_at(classifica as f32);
        // solo «Riduci animazioni» scelto nell'app, come nella gara
        let fine = if volo.is_some() { super::volo::Volo::fine() } else { f.fine() };
        let at = (self.store.settings().reduce_motion == 1).then_some(fine);
        if at.is_some() {
            f.esatta();
        }
        self.festa = Some(Run {
            genere,
            f,
            volo: volo.map(Box::new),
            t: 0.0,
            last: None,
            at,
            drawn: None,
            extra: 0,
            avg: 0.0,
            n: 0,
        });
        self.festa_tick();
        self.festa_timer.start(TimerMode::Repeated, Duration::from_millis(33), || with_ctrl(|c| c.festa_tick()));
    }

    /// Finita (o chiusa): via la scena, la memoria torna libera.
    pub(super) fn festa_stop(&mut self) {
        self.festa_timer.stop();
        if self.festa.take().is_some() {
            let ui = self.ui();
            let g = ui.global::<Festa>();
            g.set_gp_visible(false);
            g.set_frame(Image::default());
        }
    }

    /// Modalità dimostrativa: ferma la scena al tempo `t` (nella gara del mese il tempo della scena;
    /// senza: a metà del foto finish).
    #[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn festa_hold(&mut self, t: Option<f64>) {
        if let Some(r) = self.festa.as_mut() {
            r.f.esatta();
            r.drawn = None;
            r.at = Some(match (r.genere, t) {
                (Genere::Mese, Some(t)) => r.f.reale(t),
                (Genere::Mese, None) => r.f.reale(prep_px::regia::FIN) + 0.45,
                (_, t) => t.unwrap_or(3.0),
            });
        }
        self.festa_tick();
    }

    fn festa_tick(&mut self) {
        let ui = self.ui();
        let Some(r) = self.festa.as_mut() else { return };
        let g = ui.global::<Festa>();
        let now = Instant::now();
        let dt = r.last.map_or(0.0, |l| now.duration_since(l).as_secs_f64()).min(0.1);
        r.last = Some(now);
        r.t += dt;
        let sf = ui.window().scale_factor().max(0.5) as f64;
        let size = ui.window().size();
        let (mut w, mut h) = (size.width.max(1) as f64, size.height.max(1) as f64);
        let mut t = r.at.unwrap_or(r.t);
        if r.genere == Genere::Giorno {
            let (a, b) = avviso(w / sf);
            (w, h) = (a * sf, b * sf);
            if r.at.is_none() {
                t = (t - SCENDE).max(0.0);
            }
        }
        // pixel interi dello schermo per ogni pixel del quadro (niente sfocature)
        let mut k = (2.0 * sf).round().max(1.0);
        while (w / k).ceil() * (h / k).ceil() > CAP {
            k += 1.0;
        }
        k += r.extra as f64;
        let (aw, ah) = ((w / k).ceil() as usize, (h / k).ceil() as usize);
        let copre = g.get_cover() as f64 * sf / k;
        g.set_t(t as f32);
        let misura = (aw, ah, copre as i32);
        if r.at.is_some() && r.drawn == Some(misura) {
            // ferma: si ridisegna solo se la finestra cambia misura
            return;
        }
        r.drawn = Some(misura);
        match r.volo.as_mut() {
            Some(v) => v.disegna(aw, ah, copre, t),
            None => r.f.disegna(aw, ah, copre, t),
        }
        let px = r.volo.as_ref().map_or(&r.f.fr.px, |v| &v.fr.px);
        // nel buffer i byte sono già r, g, b, a
        let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(aw as u32, ah as u32);
        for (d, s) in buf.make_mut_slice().iter_mut().zip(px) {
            let [r, g, b, _] = s.to_le_bytes();
            *d = Rgba8Pixel::new(r, g, b, 255);
        }
        let kl = k / sf;
        g.set_k(kl as f32);
        g.set_frame(Image::from_rgba8(buf));
        if r.genere == Genere::Settimana && r.volo.is_none() {
            let v: Vec<FestaPunto> =
                r.f.teste.iter().map(|p| FestaPunto { x: (p.0 * kl) as f32, y: (p.1 * kl) as f32 }).collect();
            let old = g.get_heads();
            if old.row_count() != v.len() || old.iter().zip(&v).any(|(a, b)| a != *b) {
                g.set_heads(model(v));
            }
        }
        let ms = now.elapsed().as_secs_f64() * 1000.0;
        r.avg = if r.n < 3 { ms } else { r.avg * 0.9 + ms * 0.1 };
        r.n += 1;
        if r.at.is_none() && r.n > 10 && r.avg > 26.0 && r.extra < 3 {
            r.extra += 1;
            r.avg = 13.0;
        }
    }
}
