//! Armadietto (scheda Tu): il proprio mezzo girabile col dito, disegnato dal motore a pixel a
//! qualunque angolo, e la scelta tra le skin; nell'altra scheda il pilota, che si veste con cinque
//! capi, cambia pelle e capelli e si gira allo stesso modo.

use super::*;
use crate::SkinVM;
use prep_px::models::abiti::{self, Abiti};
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
/// Scala del disegno: dal doppio della gara in su, finché il mezzo riempie il palco di un telefono
/// (larghezza e altezza in pixel).
const SCALE: f64 = 2.0;
const SCALE_MAX: f64 = 4.0;
const PALCO: (i32, i32) = (320, 236);
/// Il pilota da solo è più piccolo di un mezzo: si disegna più grande.
const SCALE_PILOTA: f64 = 3.0;
/// Quadri tenuti pronti al massimo (al più 300 kB l'uno).
const CACHE_MAX: usize = 48;

/// La variante dei modelli con gli abiti salvati o ricevuti.
pub(super) fn abiti_v(s: &str) -> u64 {
    Abiti::leggi(s).variante()
}

pub(super) struct Locker {
    skin: String,
    c: u32,
    /// abiti (e posa) del disegno
    v: u64,
    /// scheda «Pilota»: si vede lui, di corsa o fermo in piedi
    pilota: bool,
    corre: bool,
    /// posto aperto dell'armadietto
    posto: usize,
    az: f64,
    el: f64,
    f: u32,
    /// tela fissa per questa skin (larghezza, altezza, punto d'appoggio): girando il mezzo non
    /// cambia misura, quindi non salta
    canvas: (usize, usize, i32, i32),
    /// scala del disegno
    s: f64,
    cache: HashMap<(i32, i32, u32), (Image, f32)>,
}

/// Tela che contiene il mezzo a ogni angolo, col punto d'appoggio (l'origine del modello) al
/// centro in orizzontale, e la scala più grande che sta sul palco.
fn canvas_for(m: prep_px::models::Model, c: u32, v: u64) -> ((usize, usize, i32, i32), f64) {
    // misurato a scala 1 (quattro volte più svelto), poi ingrandito; il margine copre gli
    // arrotondamenti, gli angoli non provati e i quadri dell'andatura (ali, fiamme, sobbalzi)
    let (mut side, mut up, mut down) = (1i32, 1i32, 1i32);
    for el in [EL_MIN, EL0, EL_MAX] {
        for i in 0..12 {
            let az = i as f64 * std::f64::consts::TAU / 12.0;
            for f in 0..8 {
                let sp = render(&m(c, f, v), az, el, 1.0, Sky::Day);
                side = side.max(sp.ox).max(sp.w as i32 - sp.ox);
                up = up.max(sp.oy);
                down = down.max(sp.h as i32 - sp.oy);
            }
        }
    }
    let tela = |s: f64| {
        let k = |v: i32| ((v as f64 + 6.0) * s).ceil() as i32;
        let (side, up, down) = (k(side), k(up), k(down));
        ((2 * side) as usize, (up + down) as usize, side, up)
    };
    let mut s = SCALE;
    while s < SCALE_MAX {
        let (w, h, ..) = tela(s + 0.25);
        if w as i32 > PALCO.0 || h as i32 > PALCO.1 {
            break;
        }
        s += 0.25;
    }
    (tela(s), s)
}

/// Il mezzo a quell'angolo e quadro dell'andatura, sulla tela fissa (sfondo trasparente), con
/// la sua cima in frazione dell'altezza (lì sopra va la foto).
#[allow(clippy::too_many_arguments)]
fn draw(
    m: prep_px::models::Model,
    c: u32,
    v: u64,
    s: f64,
    az: f64,
    el: f64,
    f: u32,
    cv: (usize, usize, i32, i32),
) -> (Image, f32) {
    let (w, h, ax, ay) = cv;
    let sp = render(&m(c, f, v), az, el, s, Sky::Day);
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
        ui.global::<AppState>().set_lk_tab(0);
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
        let set = self.store.settings();
        let (pilota, corre, posto) =
            self.locker.as_ref().map_or((false, true, abiti::PELLE), |l| (l.pilota, l.corre, l.posto));
        let skin = if pilota { "carletto" } else { prep_px::draw::skin_id(&set.car_skin) }.to_string();
        let c = self.my_color() & 0xff_ffff;
        let v = abiti_v(&set.car_abiti) | if pilota && !corre { abiti::IN_PIEDI } else { 0 };
        let Some(m) = prep_px::models::model(&skin) else { return };
        let stale = self.locker.as_ref().is_none_or(|l| l.skin != skin || l.c != c || l.v != v);
        if stale {
            let (az, el, f) = self.locker.as_ref().map(|l| (l.az, l.el, l.f)).unwrap_or((AZ0, EL0, 0));
            // il pilota ha una tela sola per tutti gli abiti: provandoli non salta e non cambia misura
            let (canvas, s) = if pilota {
                let k = |x: f64| (x * SCALE_PILOTA).ceil() as i32;
                let (side, su, giu) = (k(abiti::TELA.0), k(abiti::TELA.1), k(abiti::TELA.2));
                (((2 * side) as usize, (su + giu) as usize, side, su), SCALE_PILOTA)
            } else {
                canvas_for(m, c, v)
            };
            let cache = HashMap::new();
            self.locker = Some(Locker { canvas, s, skin: skin.clone(), c, v, pilota, corre, posto, az, el, f, cache });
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
                let i = draw(m, c, v, l.s, aq as f64 * step, eq as f64 * EL_STEP, l.f, l.canvas);
                l.cache.insert(key, i.clone());
                i
            }
        };
        // fermo in piedi respira piano
        let fps = if pilota && !corre { 5.0 } else { prep_px::models::cadence(&skin) };
        let ms = (1000.0 / fps).round() as i64;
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

impl Ctrl {
    /// Scheda dell'armadietto (0 = mezzo, 1 = pilota) e se il pilota corre o sta fermo.
    pub(super) fn locker_mode(&mut self, pilota: bool, corre: bool) {
        let Some(l) = self.locker.as_mut() else { return };
        let cambia = l.pilota != pilota;
        (l.pilota, l.corre) = (pilota, corre);
        if cambia {
            // gli abiti possono essere cambiati: i mezzi in griglia si rifanno con quelli nuovi
            if pilota {
                self.locker_wardrobe();
            } else {
                self.px_refresh_skins();
            }
        }
        self.locker_draw();
    }

    /// Apre un posto (numerati come in [`abiti::CAPI`]).
    pub(super) fn locker_slot(&mut self, p: i32) {
        if let Some(l) = self.locker.as_mut() {
            l.posto = p.clamp(0, abiti::N as i32 - 1) as usize;
        }
        self.locker_wardrobe();
    }

    /// Indossa il capo `i` del posto aperto (va anche agli altri della squadra).
    pub(super) fn locker_wear(&mut self, i: i32) {
        let Some(p) = self.locker.as_ref().map(|l| l.posto) else { return };
        let ab = Abiti::leggi(&self.store.settings().car_abiti).con(p, i.max(0) as usize);
        self.save_abiti(ab);
    }

    /// Toglie i vestiti; pelle e capelli restano.
    pub(super) fn locker_strip(&mut self) {
        self.save_abiti(Abiti::leggi(&self.store.settings().car_abiti).spoglia());
    }

    /// Mezzo o abiti cambiati qui: segna l'istante e, a scelta fatta, lo dice agli altri propri
    /// dispositivi (vedi [`Self::locker_tell_tick`]).
    pub(super) fn locker_touch(&mut self, s: &mut prep_core::store::Settings) {
        let now = Self::now_secs();
        s.locker_at = now.max(s.locker_at + 1);
        self.locker_tell = now;
    }

    /// Provando un capo dopo l'altro si manda solo l'ultimo: due secondi dopo l'ultimo tocco. Chi
    /// è spento lo trova nella scheda sui relay.
    pub(super) fn locker_tell_tick(&mut self, now: i64) {
        if self.locker_tell == 0 || now - self.locker_tell < 2 {
            return;
        }
        self.locker_tell = 0;
        if self.p2p.as_ref().is_some_and(|p| p.started) {
            self.with_engine(Sess::Sync, |e, c| e.reannounce(c));
            // subito anche la scheda: spesso dopo aver scelto si chiude l'app
            self.own_card_tick(now, true);
        }
    }

    /// Armadietto di un altro proprio dispositivo: se è più recente vale anche qui.
    pub(super) fn locker_in(&mut self, l: &prep_core::p2p::Locker) {
        let mut s = self.store.settings();
        if !l.replaces(&s.locker()) {
            return;
        }
        (s.car_skin, s.car_abiti, s.locker_at) = (l.skin.clone(), l.abiti.clone(), l.at);
        let _ = self.store.save_settings(&s);
        self.locker_tell = 0;
        self.px_refresh_mine();
        self.notify_car();
        if self.locker.is_some() {
            self.px_refresh_skins();
            self.locker_wardrobe();
            self.locker_draw();
        }
        self.group_send();
        self.refresh_group();
    }

    fn save_abiti(&mut self, ab: Abiti) {
        let mut s = self.store.settings();
        let new = ab.scrivi();
        if s.car_abiti == new {
            return;
        }
        s.car_abiti = new;
        self.locker_touch(&mut s);
        let _ = self.store.save_settings(&s);
        self.px_refresh_mine();
        self.notify_car();
        self.locker_wardrobe();
        self.locker_draw();
        self.group_send();
        self.refresh_group();
    }

    /// I capi del posto aperto, ognuno provato sopra gli altri abiti che si hanno addosso.
    fn locker_wardrobe(&mut self) {
        let Some(p) = self.locker.as_ref().map(|l| l.posto) else { return };
        let ab = Abiti::leggi(&self.store.settings().car_abiti);
        let c = self.my_color() & 0xff_ffff;
        let (w, h) = abiti::RITRATTO;
        let v: Vec<SkinVM> = abiti::CAPI[p]
            .iter()
            .enumerate()
            .map(|(i, (id, nome))| {
                let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
                for (d, x) in buf.make_mut_slice().iter_mut().zip(abiti::ritratto(ab.con(p, i), p, c)) {
                    *d = Rgba8Pixel::new((x >> 16) as u8, (x >> 8) as u8, x as u8, (x >> 24) as u8);
                }
                SkinVM { id: ss(id), name: ss(nome), img: Image::from_rgba8(buf), sel: ab.capi[p] as usize == i }
            })
            .collect();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_lk_slot(p as i32);
        st.set_lk_dressed(!ab.svestito());
        st.set_lk_items(model(v));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_tela_contiene_il_mezzo_a_ogni_angolo() {
        for id in prep_px::models::SKINS {
            let m = prep_px::models::model(id).unwrap();
            let ((w, h, ax, ay), s) = canvas_for(m, 0x2b8fd6, 0);
            for i in 0..12 {
                let az = i as f64 * 0.53;
                for el in [EL_MIN, 0.6, EL_MAX] {
                    let sp = render(&m(0x2b8fd6, 3, 0), az, el, s, Sky::Day);
                    // nessun pixel del mezzo resta fuori dalla tela
                    assert!(ax - sp.ox >= 0 && ay - sp.oy >= 0, "{id}");
                    assert!(ax - sp.ox + sp.w as i32 <= w as i32 && ay - sp.oy + sp.h as i32 <= h as i32, "{id}");
                }
            }
        }
    }
}
