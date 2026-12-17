//! Armadietto (scheda Tu): il proprio mezzo girabile col dito, disegnato dal motore a pixel a
//! qualunque angolo, e la scelta tra le skin. Il pilota è ancora in sviluppo (solo i posti).

use super::*;
use prep_px::sol::{render, Sky};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::collections::HashMap;

/// Passi dell'angolo attorno al mezzo (3,75° l'uno) e dell'inclinazione (in radianti).
const AZ_STEPS: i32 = 96;
const EL_STEP: f64 = 0.05;
/// Inclinazione: quasi di lato … quasi dall'alto; all'apertura come le anteprime delle skin.
const EL_MIN: f64 = 0.08;
const EL_MAX: f64 = 1.05;
const AZ0: f64 = 0.75;
const EL0: f64 = 0.32;
/// Gradi per pixel trascinato (in radianti): un giro intero con circa due larghezze di schermo.
const TURN: f64 = 0.012;
const TILT: f64 = 0.006;
/// Scala del disegno: il doppio della gara, così il mezzo riempie il palco con più dettagli.
const SCALE: f64 = 2.0;
/// Quadri tenuti pronti al massimo (circa 150 kB l'uno).
const CACHE_MAX: usize = 96;

pub(super) struct Locker {
    skin: String,
    c: u32,
    az: f64,
    el: f64,
    f: u32,
    /// tela fissa per questa skin (larghezza, altezza, punto d'appoggio): girando il mezzo non
    /// cambia misura, quindi non salta
    canvas: (usize, usize, i32, i32),
    cache: HashMap<(i32, i32, u32), (Image, f32)>,
}

/// Tela che contiene il mezzo a ogni angolo, col punto d'appoggio (l'origine del modello) al
/// centro in orizzontale.
fn canvas_for(m: prep_px::models::Model, c: u32) -> (usize, usize, i32, i32) {
    // misurato a scala 1 (quattro volte più svelto), poi ingrandito; il margine copre gli
    // arrotondamenti, gli angoli non provati e i quadri dell'andatura (ali, fiamme, sobbalzi)
    let (mut side, mut up, mut down) = (1i32, 1i32, 1i32);
    for el in [EL_MIN, EL0, EL_MAX] {
        for i in 0..12 {
            let az = i as f64 * std::f64::consts::TAU / 12.0;
            for f in 0..8 {
                let sp = render(&m(c, f, 0), az, el, 1.0, Sky::Day);
                side = side.max(sp.ox).max(sp.w as i32 - sp.ox);
                up = up.max(sp.oy);
                down = down.max(sp.h as i32 - sp.oy);
            }
        }
    }
    let k = |v: i32| (v as f64 * SCALE).ceil() as i32;
    let mg = (6.0 * SCALE) as i32;
    let (side, up, down) = (k(side) + mg, k(up) + mg, k(down) + mg);
    ((2 * side) as usize, (up + down) as usize, side, up)
}

/// Il mezzo a quell'angolo e quadro dell'andatura, sulla tela fissa (sfondo trasparente), con
/// la sua cima in frazione dell'altezza (lì sopra va la foto).
fn draw(m: prep_px::models::Model, c: u32, az: f64, el: f64, f: u32, cv: (usize, usize, i32, i32)) -> (Image, f32) {
    let (w, h, ax, ay) = cv;
    let sp = render(&m(c, f, 0), az, el, SCALE, Sky::Day);
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
    let px = buf.make_mut_slice();
    let mut top = h as i32;
    for y in 0..sp.h {
        for x in 0..sp.w {
            let Some(v) = sp.at(x, y) else { continue };
            let cx = ax - sp.ox + x as i32;
            let cy = ay - sp.oy + y as i32;
            if cx < 0 || cy < 0 || cx as usize >= w || cy as usize >= h {
                continue;
            }
            top = top.min(cy);
            px[cy as usize * w + cx as usize] = Rgba8Pixel::new((v >> 16) as u8, (v >> 8) as u8, v as u8, 255);
        }
    }
    let top = top.min(ay) as f32 / h.max(1) as f32;
    (Image::from_rgba8(buf), top)
}

impl Ctrl {
    /// Apre l'armadietto (dalla scheda Tu, dalle Opzioni o dal proprio mezzo in gara).
    pub(super) fn locker_open(&mut self) {
        let cur = self.ui().global::<AppState>().get_page();
        self.locker_return = if cur == P_LOCKER { self.locker_return } else { cur };
        self.px_refresh_skins();
        self.locker = None;
        self.locker_draw();
        let ui = self.ui();
        ui.global::<AppState>().set_tab(3);
        ui.global::<AppState>().set_fab_open(false);
        self.set_page(P_LOCKER);
    }

    /// Chiude l'armadietto: si torna da dove si era venuti e si libera la memoria dei quadri.
    pub(super) fn locker_close(&mut self) {
        self.locker = None;
        let back = self.locker_return;
        if back == P_GROUP {
            self.go_tab(2);
        } else {
            self.go_tab(3);
        }
    }

    /// Ridisegna il mezzo scelto (nuova skin, nuovo angolo o quadro dell'andatura).
    pub(super) fn locker_draw(&mut self) {
        let skin = prep_px::draw::skin_id(&self.store.settings().car_skin).to_string();
        let c = self.my_color() & 0xff_ffff;
        let Some(m) = prep_px::models::model(&skin) else { return };
        let stale = self.locker.as_ref().is_none_or(|l| l.skin != skin || l.c != c);
        if stale {
            let (az, el) = self.locker.as_ref().map(|l| (l.az, l.el)).unwrap_or((AZ0, EL0));
            self.locker =
                Some(Locker { canvas: canvas_for(m, c), skin: skin.clone(), c, az, el, f: 0, cache: HashMap::new() });
        }
        let Some(l) = self.locker.as_mut() else { return };
        let step = std::f64::consts::TAU / AZ_STEPS as f64;
        let aq = ((l.az / step).round() as i32).rem_euclid(AZ_STEPS);
        let eq = (l.el / EL_STEP).round() as i32;
        let key = (aq, eq, l.f);
        let (img, top) = match l.cache.get(&key) {
            Some(i) => i.clone(),
            None => {
                if l.cache.len() >= CACHE_MAX {
                    l.cache.clear();
                }
                let i = draw(m, c, aq as f64 * step, eq as f64 * EL_STEP, l.f, l.canvas);
                l.cache.insert(key, i.clone());
                i
            }
        };
        let ms = (1000.0 / prep_px::models::cadence(&skin)).round() as i64;
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_lk_img(img);
        st.set_lk_top(top);
        st.set_lk_ms(ms as i32);
    }

    /// Trascinamento sul mezzo: di lato gira, in su e in giù si inclina.
    pub(super) fn locker_turn(&mut self, dx: f32, dy: f32) {
        if let Some(l) = self.locker.as_mut() {
            l.az -= dx as f64 * TURN;
            l.el = (l.el + dy as f64 * TILT).clamp(EL_MIN, EL_MAX);
        }
        self.locker_draw();
    }

    /// Quadro successivo dell'andatura (fermo con le animazioni ridotte: lo decide la pagina).
    pub(super) fn locker_tick(&mut self) {
        if self.ui().global::<AppState>().get_page() != P_LOCKER {
            self.locker = None;
            return;
        }
        if let Some(l) = self.locker.as_mut() {
            l.f = (l.f + 1) % 8;
        }
        self.locker_draw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_tela_contiene_il_mezzo_a_ogni_angolo() {
        for id in prep_px::models::SKINS {
            let m = prep_px::models::model(id).unwrap();
            let (w, h, ax, ay) = canvas_for(m, 0x2b8fd6);
            for i in 0..12 {
                let az = i as f64 * 0.53;
                for el in [EL_MIN, 0.6, EL_MAX] {
                    let sp = render(&m(0x2b8fd6, 3, 0), az, el, SCALE, Sky::Day);
                    // nessun pixel del mezzo resta fuori dalla tela
                    assert!(ax - sp.ox >= 0 && ay - sp.oy >= 0, "{id}");
                    assert!(ax - sp.ox + sp.w as i32 <= w as i32 && ay - sp.oy + sp.h as i32 <= h as i32, "{id}");
                }
            }
        }
    }
}
