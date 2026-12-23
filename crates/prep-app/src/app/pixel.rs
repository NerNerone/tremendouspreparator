//! La gara di Squadra vista a pixel (motore [`prep_px`]): un quadro circa 30 volte al secondo, solo
//! mentre si segue la propria monoposto e il riquadro è sullo schermo (lo dice il
//! componente stesso, che ogni mezzo secondo chiama `px-ping`). Nomi e tocchi restano in Slint,
//! sopra il quadro, nei punti che il motore restituisce.

use super::locker::abiti_v;
use super::*;
use crate::{PxTagVM, SkinVM};
use chrono::Timelike;
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, SkinOpt};
use prep_px::fx;
use prep_px::griglia::{Scivola, Segui};
use prep_px::intro;
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::sosta::{sosta, sosta_mezzo, Fermo, Mezzo, Sosta, RIPARTE};
use prep_px::track::Env;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::collections::HashMap;

/// pixel del quadro al più (costo del disegno), prima del regolatore
const CAP: f64 = 46_000.0;
/// quadri riusciti dopo i quali si spegne il segnale di ripiego
const GOOD: u32 = 45;

/// A che punto è la sosta di chi c'era già aprendo la vista (secondi): attrezzi a posto, si lavora.
const GIA_AI_BOX: f64 = 20.0;

/// Il pit stop di un mezzo: l'entrata si vede solo se si stava guardando mentre si fermava.
struct AiBox {
    dal: Instant,
    /// secondi di sosta già passati a `dal`
    base: f64,
    /// da quando è ripartito
    via: Option<Instant>,
    /// dove sono i suoi box, in unità di pista
    strada: f64,
}

impl AiBox {
    /// Secondi dall'inizio della sosta e, se è ripartito, dalla ripartenza.
    fn tempi(&self, now: Instant) -> (f64, Option<f64>) {
        let s = |t: Instant| now.duration_since(t).as_secs_f64();
        (self.base + s(self.dal), self.via.map(s))
    }
}

pub(super) struct Px {
    env: Env,
    sky: Sky,
    world: World,
    cache: Cache,
    frame: Frame,
    tags: Rc<VecModel<PxTagVM>>,
    /// posizione disegnata di ogni macchina (giri), che segue quella della gara senza scatti
    cars: HashMap<String, Segui>,
    /// di quanto ognuna è disegnata più indietro per non toccare chi ha davanti (unità di pista)
    gap: HashMap<String, Scivola>,
    /// chi è ai box, o ne sta uscendo
    soste: HashMap<String, AiBox>,
    cam: Option<Segui>,
    cam_h: Option<f64>,
    /// quanto la telecamera è spostata di lato rispetto al centro della pista (ai box)
    cam_lato: Option<f64>,
    start: Instant,
    last: Option<Instant>,
    /// quadri riusciti in questa apertura
    good: u32,
    /// regolatore: pixel in più per lato se il telefono non ce la fa, e media dei tempi (ms)
    extra: u32,
    avg: f64,
    slow: bool,
    /// «Scendi in pista» in corso (da quando), fine (per la dissolvenza) e se si era in gara
    intro: Option<Instant>,
    intro_end: Option<Instant>,
    was_racing: Option<bool>,
    /// il proprio mezzo visto da dentro, già disegnato
    cockpit: intro::Cockpit,
}

/// Il circuito del giorno diventa uno dei cinque ambienti.
pub(super) fn env_of(ci: usize) -> Env {
    Env::ALL[ci % Env::ALL.len()]
}

/// La luce dell'ora del giorno (ora locale).
pub(super) fn sky_now() -> Sky {
    match Local::now().hour() {
        7..=17 => Sky::Day,
        6 | 18 | 19 => Sky::Sunset,
        _ => Sky::Night,
    }
}

/// Sfuma a quadretti (Bayer 4×4) le ultime `rows` righe del quadro nel colore `c`: la riga più
/// in basso è tutta del colore, quella più in alto quasi intatta.
pub(super) fn fade_bottom(px: &mut [u32], w: usize, h: usize, rows: usize, c: u32) {
    const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let rows = rows.min(h);
    for j in 0..rows {
        let y = h - rows + j;
        let t = (j + 1) as f64 / rows as f64;
        for x in 0..w {
            if (BAYER[(y % 4) * 4 + x % 4] as f64 + 0.5) / 16.0 < t {
                if let Some(p) = px.get_mut(y * w + x) {
                    *p = c;
                }
            }
        }
    }
}

/// La stessa sfumatura a quadretti di [`fade_bottom`] come striscia a parte (bianca dove copre,
/// trasparente altrove), da colorare e mettere in fondo alla card sopra il circuito dall'alto.
fn fade_strip() -> Image {
    const W: usize = 1024;
    const ROWS: usize = 7;
    let mut px = vec![0u32; W * ROWS];
    fade_bottom(&mut px, W, ROWS, ROWS, u32::MAX);
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(W as u32, ROWS as u32);
    for (d, s) in buf.make_mut_slice().iter_mut().zip(&px) {
        *d = if *s == u32::MAX { Rgba8Pixel::new(255, 255, 255, 255) } else { Rgba8Pixel::new(0, 0, 0, 0) };
    }
    Image::from_rgba8(buf)
}

fn rgb_of(c: slint::Color) -> u32 {
    (c.red() as u32) << 16 | (c.green() as u32) << 8 | c.blue() as u32
}

/// Anteprima di una skin (tre quarti davanti, di giorno) come immagine con lo sfondo trasparente.
fn preview(id: &str, c: u32, v: u64) -> Option<Image> {
    let m = prep_px::models::model(id)?;
    let sp = prep_px::sol::render(&m(c, 0, v), 0.75, 0.32, 1.0, Sky::Day);
    if sp.w == 0 || sp.h == 0 {
        return None;
    }
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(sp.w as u32, sp.h as u32);
    for (d, v) in buf.make_mut_slice().iter_mut().zip(&sp.px) {
        *d = if *v == 0 {
            Rgba8Pixel::new(0, 0, 0, 0)
        } else {
            Rgba8Pixel::new((v >> 16) as u8, (v >> 8) as u8, *v as u8, 255)
        };
    }
    Some(Image::from_rgba8(buf))
}

impl Ctrl {
    /// Miniatura del mezzo di un membro (classifica), nel suo colore; tenuta pronta.
    pub(super) fn skin_thumb(&mut self, skin: &str, color: u32, v: u64) -> Image {
        let id = prep_px::draw::skin_id(skin).to_string();
        let c = color & 0xff_ffff;
        if let Some(i) = self.skin_thumbs.get(&(id.clone(), c, v)) {
            return i.clone();
        }
        if self.skin_thumbs.len() >= 64 {
            self.skin_thumbs.clear();
        }
        let img = preview(&id, c, v).unwrap_or_default();
        self.skin_thumbs.insert((id, c, v), img.clone());
        img
    }

    /// Le skin da scegliere in Opzioni, nel colore della propria monoposto.
    pub(super) fn px_refresh_skins(&mut self) {
        let set = self.store.settings();
        let chosen = prep_px::draw::skin_id(&set.car_skin);
        let k = (self.my_color() & 0xff_ffff, abiti_v(&set.car_abiti));
        if self.skin_previews.as_ref().is_none_or(|(pk, _)| *pk != k) {
            let imgs = prep_px::models::SKINS.iter().map(|id| preview(id, k.0, k.1).unwrap_or_default()).collect();
            self.skin_previews = Some((k, imgs));
        }
        let Some((_, imgs)) = &self.skin_previews else { return };
        let v: Vec<SkinVM> = prep_px::models::SKINS
            .iter()
            .zip(imgs)
            .map(|(k, img)| SkinVM {
                id: ss(k),
                name: ss(prep_px::models::name(k)),
                img: img.clone(),
                sel: *k == chosen,
            })
            .collect();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_car_skins(model(v));
        st.set_car_skin_name(ss(prep_px::models::name(chosen)));
        let i = prep_px::models::SKINS.iter().position(|k| *k == chosen).unwrap_or(0);
        st.set_car_skin_img(imgs.get(i).cloned().unwrap_or_default());
    }

    /// Rifà solo l'anteprima del proprio mezzo (scheda Tu) quando cambiano gli abiti.
    pub(super) fn px_refresh_mine(&mut self) {
        let set = self.store.settings();
        let id = prep_px::draw::skin_id(&set.car_skin);
        let img = preview(id, self.my_color() & 0xff_ffff, abiti_v(&set.car_abiti)).unwrap_or_default();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_car_skin_img(img);
        st.set_car_skin_name(ss(prep_px::models::name(id)));
    }

    /// Sceglie la skin (va anche agli altri della squadra).
    pub(super) fn set_car_skin(&mut self, id: &str) {
        let id = prep_px::draw::skin_id(id);
        let mut s = self.store.settings();
        let new = if id == "mono" { String::new() } else { id.to_string() };
        if s.car_skin != new {
            s.car_skin = new;
            self.locker_touch(&mut s);
        }
        let _ = self.store.save_settings(&s);
        self.px_refresh_skins();
        // subito, non al prossimo secondo: spesso dopo aver scelto si chiude l'app
        self.notify_car();
        if self.locker.is_some() {
            self.locker_draw();
        }
        self.group_send();
        self.refresh_group();
    }

    /// All'avvio. Se l'ultima volta l'app si è chiusa mentre disegnava la gara da vicino, si
    /// riparte dal circuito visto dall'alto («Segui» la riapre).
    pub(super) fn px_init(&mut self) {
        let mut s = self.store.settings();
        if s.px_guard {
            s.px_guard = false;
            let _ = self.store.save_settings(&s);
            self.px_fallback = true;
        }
        self.ui().global::<AppState>().set_px_fade_strip(fade_strip());
    }

    /// Il riquadro a pixel è sullo schermo (ogni mezzo secondo) e la sua misura.
    pub(super) fn px_ping(&mut self, w: f32, h: f32, foot: f32) {
        self.px_size = (w, h, foot);
        self.px_seen = Some(Instant::now());
        if !self.px_timer.running() && self.px_should_run() {
            let ms = if self.px.as_ref().is_some_and(|p| p.slow) { 66 } else { 33 };
            self.px_timer.start(TimerMode::Repeated, Duration::from_millis(ms), || with_ctrl(|c| c.px_tick()));
            self.px_tick();
        }
    }

    fn px_stop(&mut self) {
        self.px_timer.stop();
        // via sprite e quadro: la memoria torna libera finché non si riapre
        self.px = None;
        self.px_guard_clear();
    }

    /// Il segnale di ripiego vale solo mentre si disegnano i primi quadri: chiusa la vista (o
    /// l'app in sottofondo, dove Android può chiuderla quando vuole) non c'è stato nessun crash.
    pub(super) fn px_guard_clear(&mut self) {
        let mut s = self.store.settings();
        if s.px_guard {
            s.px_guard = false;
            let _ = self.store.save_settings(&s);
        }
    }

    fn px_should_run(&self) -> bool {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        !st.get_race_overview()
            && self.px_seen.is_some_and(|t| t.elapsed() < Duration::from_millis(1500))
            && self.px_size.0 >= 1.0
            && self.px_size.1 >= 1.0
    }

    fn px_tick(&mut self) {
        if !self.px_should_run() {
            // il segnale «visibile» in ritardo (telefono occupato): si salta il quadro ma si tiene
            // tutto (mondo, posizioni, telecamera), altrimenti si ripartirebbe da capo con un
            // salto; si libera la memoria solo dall'alto o se non si vede da un po'
            let ui = self.ui();
            let st = ui.global::<AppState>();
            let late = !st.get_race_overview() && self.px_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
            if !late {
                self.px_stop();
            }
            return;
        }
        let t_start = Instant::now();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        // sotto il profilo aperto a tutta larghezza la gara non si vede: resta ferma
        if st.get_pf_cover() {
            return;
        }
        // solo «Riduci animazioni» scelto nell'app: quello di sistema lo spegne anche il
        // risparmio energetico, e la gara restava un quadro fermo senza andature
        let reduce = self.store.settings().reduce_motion == 1;
        let env = env_of(self.circuit_shown.unwrap_or(0));
        let sky = sky_now();
        let fresh = self.px.as_ref().is_none_or(|p| p.env != env || p.sky != sky);
        if fresh {
            let tags = self.px.as_ref().map(|p| p.tags.clone()).unwrap_or_default();
            let keep = self.px.take();
            self.px = Some(Px {
                env,
                sky,
                world: World::new(env, sky),
                cache: Cache::default(),
                frame: Frame::new(0, 0),
                tags,
                cars: HashMap::new(),
                gap: HashMap::new(),
                soste: HashMap::new(),
                cam: None,
                cam_h: None,
                cam_lato: None,
                start: keep.as_ref().map(|p| p.start).unwrap_or_else(Instant::now),
                last: None,
                good: keep.as_ref().map(|p| p.good).unwrap_or(0),
                extra: keep.as_ref().map(|p| p.extra).unwrap_or(0),
                avg: 0.0,
                slow: keep.as_ref().is_some_and(|p| p.slow),
                intro: keep.as_ref().and_then(|p| p.intro),
                intro_end: keep.as_ref().and_then(|p| p.intro_end),
                was_racing: keep.as_ref().and_then(|p| p.was_racing),
                cockpit: intro::Cockpit::default(),
            });
        }
        // segnale di ripiego: acceso finché i primi quadri non sono andati
        let first = self.px.as_ref().is_some_and(|p| p.good == 0);
        if first {
            let mut s = self.store.settings();
            if !s.px_guard {
                s.px_guard = true;
                let _ = self.store.save_settings(&s);
            }
        }
        let sf = ui.window().scale_factor().max(0.5) as f64;
        let (lw, lh, foot) = (self.px_size.0 as f64, self.px_size.1 as f64, self.px_size.2 as f64);
        let cars_m = st.get_cars();
        let cam_f = st.get_cam_f() as f64;
        let cam_v = st.get_cam_speed() as f64;
        let my = (0..cars_m.row_count()).filter_map(|i| cars_m.row_data(i)).find(|c| c.me);
        let go = self.px_go.is_some_and(|g| g.elapsed() < Duration::from_secs(3));
        let req = std::mem::take(&mut self.px_intro_req);
        let cars_at = self.cars_at;
        let cam_other = self.cam_other.clone();
        let ghost = self.ghost;
        // card della gara: righe in fondo che sfumano a quadretti nel colore della card
        let fade = st.get_px_fade().clamp(0, 32) as usize;
        let fc = st.get_px_fade_color();
        let fade_c = u32::from_le_bytes([fc.red(), fc.green(), fc.blue(), 255]);
        let Some(p) = self.px.as_mut() else { return };
        // misura: pixel interi dello schermo per ogni pixel del quadro (niente sfocature)
        let (pw, ph) = (lw * sf, lh * sf);
        let mut k = (2.0 * sf).round().max(1.0);
        while (pw / k).ceil() * (ph / k).ceil() > CAP {
            k += 1.0;
        }
        k += p.extra as f64;
        let (aw, ah) = ((pw / k).ceil() as usize, (ph / k).ceil() as usize);
        p.frame.resize(aw, ah);
        let now = Instant::now();
        let t = if reduce { 1.2 } else { now.duration_since(p.start).as_secs_f64() };
        let dt = p.last.map(|l| now.duration_since(l).as_secs_f64()).unwrap_or(0.0).min(0.5);
        p.last = Some(now);
        // tempo per seguire le posizioni (secondi da quando la vista è aperta)
        let secs = now.duration_since(p.start).as_secs_f64();
        // e quando la gara ha calcolato le posizioni che si stanno seguendo
        let dato = cars_at
            .map(|a| {
                if a >= p.start {
                    a.duration_since(p.start).as_secs_f64()
                } else {
                    -p.start.duration_since(a).as_secs_f64()
                }
            })
            .unwrap_or(secs);
        let w = &p.world;
        let tr = &w.t;
        // dove sono le macchine in pista (giri) e, per non vederle una sopra l'altra, di quanto
        // arretra ognuna rispetto a chi ha davanti; l'arretramento cambia piano, senza salti
        let mut pos: HashMap<String, f64> = HashMap::new();
        let mut on: Vec<(String, prep_px::griglia::Auto)> = vec![];
        // la telecamera segue la macchina disegnata (quella scelta, una a caso o la propria), non la
        // posizione grezza: così la macchina resta ferma sullo schermo anche quando la sua
        // posizione si sta riallineando (ingresso nella vista, paracadute, aggiornamenti in ritardo)
        let mut cam_id: Option<String> = None;
        let mut my_id: Option<String> = None;
        // ai box il mezzo sta di lato alla pista: la telecamera ci si sposta, invece di guardare
        // la strada vuota
        let (mut lato, mut lato_me) = (0.0, 0.0);
        let box_d = |c: &crate::CarVM| c.side as f64 * (tr.hw + 20.0);
        // come sta il mezzo di chi è ai box o ne sta uscendo
        let mut fermi: HashMap<String, Mezzo> = HashMap::new();
        for i in 0..cars_m.row_count() {
            let Some(c) = cars_m.row_data(i) else { continue };
            if c.parked || c.offline {
                continue;
            }
            let id = c.id.to_string();
            let visto = p.cars.contains_key(&id);
            let slot = p.cars.entry(id.clone()).or_insert_with(|| Segui::new(c.f as f64, c.v as f64, dato, secs));
            let f = slot.passo(c.f as f64, c.v as f64, dato, secs);
            if c.pit {
                let b = p.soste.entry(id.clone()).or_insert_with(|| AiBox {
                    dal: now,
                    base: if visto { 0.0 } else { GIA_AI_BOX },
                    via: None,
                    strada: 0.0,
                });
                // rientrato mentre stava ripartendo: si rifà l'entrata
                if b.via.take().is_some() {
                    (b.dal, b.base) = (now, 0.0);
                }
                // animazioni ridotte: la scena ferma, a lavoro in corso
                if reduce {
                    (b.dal, b.base) = (now, GIA_AI_BOX);
                }
                b.strada = f * tr.l;
            } else if let Some(b) = p.soste.get_mut(&id) {
                let via = *b.via.get_or_insert(now);
                if reduce || now.duration_since(via).as_secs_f64() >= RIPARTE {
                    p.soste.remove(&id);
                }
            }
            if let Some(b) = p.soste.get(&id) {
                let (da, via) = b.tempi(now);
                let m = sosta_mezzo(prep_px::draw::skin_id(&c.skin), abiti_v(&c.abiti), da, via);
                fermi.insert(id.clone(), m);
            }
            let ai_box = fermi.get(&id).map_or(0.0, |m| m.dentro * box_d(&c));
            if cam_other.as_deref() == Some(id.as_str()) {
                cam_id = Some(id.clone());
                lato = ai_box;
            }
            if c.me {
                my_id = Some(id.clone());
                lato_me = ai_box;
            }
            if !c.pit {
                let (lungo, largo) = prep_px::models::ingombro(prep_px::draw::skin_id(&c.skin));
                on.push((
                    id.clone(),
                    prep_px::griglia::Auto { s: f * tr.l, corsia: c.lane.round() as i32, lungo, largo },
                ));
            }
            pos.insert(id, f);
        }
        let auto: Vec<prep_px::griglia::Auto> = on.iter().map(|(_, a)| *a).collect();
        let want = prep_px::griglia::arretra(&auto, tr.l, tr.hw * 0.55);
        for ((id, _), d) in on.iter().zip(want) {
            let g = p.gap.entry(id.clone()).or_insert_with(|| Scivola::new(d));
            if reduce {
                *g = Scivola::new(d);
            } else {
                g.passo(d, dt);
            }
        }
        // ai box l'arretramento torna a zero piano (e da lì riparte all'uscita), senza salti
        for (id, g) in p.gap.iter_mut() {
            if !on.iter().any(|(k, ..)| k == id) {
                if reduce {
                    *g = Scivola::new(0.0);
                } else {
                    g.passo(0.0, dt);
                }
            }
        }
        p.gap.retain(|k, _| pos.contains_key(k));
        p.soste.retain(|k, _| pos.contains_key(k));
        // telecamera: la stessa posizione che segue la gara (la propria o quella scelta)
        let raw =
            p.cam.get_or_insert_with(|| Segui::new(cam_f, cam_v, dato, secs)).passo(cam_f, cam_v, dato, secs) * tr.l;
        let segui_me = cam_id.is_none();
        let cs = cam_id
            .or(my_id)
            .and_then(|id| Some(pos.get(&id)? * tr.l + p.gap.get(&id).map_or(0.0, |g| g.g)))
            .unwrap_or(raw);
        if segui_me {
            lato = lato_me;
        }
        let g = p.cam_lato.get_or_insert(lato);
        if reduce {
            *g = lato;
        } else {
            // in un secondo scarso, entrando e uscendo dai box
            *g += (lato - *g) * (1.0 - 0.02f64.powf(dt));
        }
        let me = tr.pt(cs, *g);
        let look = tr.at(cs + 60.0);
        let ch = match p.cam_h {
            Some(h) if !reduce => {
                let d = look.h - h;
                let d = d.sin().atan2(d.cos());
                // come nei mockup (6% a quadro a 60 al secondo), ma a tempo
                h + d * (1.0 - 0.94f64.powf(dt * 60.0))
            }
            _ => look.h,
        };
        p.cam_h = Some(ch);
        // scendi in pista: quando la propria entra in gara mentre si guarda (non con le
        // animazioni ridotte, non aprendo la vista a gara già partita)
        let racing = my.as_ref().is_some_and(|c| c.racing && !c.pit && !c.parked);
        // chi riparte dai box non rifà il semaforo: si vede l'uscita dalla sosta
        let dai_box = my.as_ref().is_some_and(|c| fermi.contains_key(c.id.as_str()));
        if !reduce && (req || (racing && !dai_box && (go || p.was_racing == Some(false)))) {
            p.intro = Some(now);
            p.intro_end = None;
        }
        p.was_racing = Some(racing);
        if racing || !go {
            self.px_go = None;
        }
        let mut iu = p.intro.map(|i| now.duration_since(i).as_secs_f64());
        if iu.is_some_and(|u| u >= intro::DUR) || reduce {
            if p.intro.take().is_some() {
                p.intro_end = Some(now);
            }
            iu = None;
        }
        let fo = (aw as f64 * 0.95).min(ah as f64 * 1.5);
        let lift = foot * sf / k / 2.0;
        let (my_skin, my_col, my_abiti) = my
            .as_ref()
            .map(|c| (prep_px::draw::skin_id(&c.skin), rgb_of(c.color), abiti_v(&c.abiti)))
            .unwrap_or(("mono", 0, 0));
        let cam = match iu {
            Some(u) => {
                let lane = my.as_ref().map(|c| c.lane as f64 * tr.hw * 0.55).unwrap_or(0.0);
                let a = tr.pt(cs + intro::advance(u), lane);
                intro::camera(a.x, a.y, a.h, my_skin, aw, ah, lift * 2.0)
            }
            None => Camera::new(me.x, me.y, 14.0, ch, fo * 1.02, fo, aw, ah, AZ0, EL0, 34.0, Some((0.0, -lift))),
        };
        p.cache.begin_frame();
        background(w, &mut p.frame.px, &cam, t);
        let mut items = vec![];
        prop_items(w, &cam, &mut items, t);
        // chi è ogni mezzo disegnato (per i cartellini): id, nome, colore, sé, foto, iniziale
        let mut ids: Vec<(String, String, u32, bool, Option<Image>, String)> = vec![];
        let mut fxc: Vec<fx::FxCar> = vec![];
        for i in 0..cars_m.row_count() {
            let Some(c) = cars_m.row_data(i) else { continue };
            // chi ha finito o non è collegato aspetta nel paddock (sotto, in Slint)
            if c.parked || c.offline || (iu.is_some() && c.me) {
                continue;
            }
            let id = c.id.to_string();
            let f = pos.get(&id).copied().unwrap_or(c.f as f64);
            let corsia = c.lane as f64 * tr.hw * 0.55;
            let m = fermi.get(&id);
            let d = m.map_or(corsia, |m| m.dentro * box_d(&c) + (1.0 - m.dentro) * corsia);
            let back = p.gap.get(&id).map_or(0.0, |g| g.g);
            let strada = f * tr.l + back;
            let a = tr.pt(strada, d);
            let tag = ids.len() as u32 + 1;
            let col = rgb_of(c.color);
            let (skin, v) = (prep_px::draw::skin_id(&c.skin), abiti_v(&c.abiti));
            // la propria a grandezza fissa solo quando la cinepresa segue lei: seguendo un
            // altro va in prospettiva come tutti (prima restava enorme anche lontana)
            let s = (c.me && segui_me).then_some(1.0);
            // chi passa vicino alla cinepresa cresce fin dove serve (`big`): prima si fermava a 1,25
            if let Some(b) = p.soste.get(&id) {
                let (da, via) = b.tempi(now);
                let q = tr.pt(b.strada, box_d(&c));
                let car = Fermo {
                    skin,
                    i: i as u32,
                    v,
                    s,
                    big: true,
                    x: q.x,
                    y: q.y,
                    h: q.h,
                    c: col,
                    seed: i as u32,
                    ..Default::default()
                };
                sosta(&cam, w, &Sosta { car, da, via }, &mut items);
            }
            let o = SkinOpt {
                skin,
                c: col,
                v: m.map_or(v, |m| m.v),
                fr: m.and_then(|m| m.fr),
                i: i as u32,
                s,
                big: true,
                shade: if c.zap { fx::zap_shade(t, i as u32) } else { 0.0 },
                tag,
                ..Default::default()
            };
            if let Some(it) = skin_item(&cam, a.x, a.y, m.map_or(0.0, |m| m.z), a.h, o) {
                items.push(it);
                ids.push((
                    id,
                    c.name.to_string(),
                    col,
                    c.me,
                    c.has_photo.then(|| c.photo.clone()),
                    c.initial.to_string(),
                ));
                let chute = c.chute && !c.parked;
                fxc.push(fx::FxCar {
                    tag,
                    skin,
                    i: i as u32,
                    v: m.map_or(v, |m| m.v),
                    fr: m.and_then(|m| m.fr),
                    s,
                    big: true,
                    x: a.x,
                    y: a.y,
                    h: a.h,
                    pos: strada,
                    c: col,
                    fx: fx::gate(c.fx.max(0) as u32, c.racing, c.parked, chute, c.zap),
                    zap: c.zap,
                    chute,
                    level: c.level as f64,
                    plan: c.plan as f64,
                    seed: i as u32,
                    ..Default::default()
                });
            }
        }
        p.cars.retain(|k, _| pos.contains_key(k));
        // il proprio mezzo di ieri a quest'ora: semitrasparente, senza effetti, fuori dalla classifica
        if let (Some((f, v, at)), Some(c), None) = (ghost, my.as_ref().filter(|c| c.racing && !c.pit), iu) {
            let f = f + v * now.duration_since(at).as_secs_f64();
            let a = tr.pt(f * tr.l, tr.hw * 0.55);
            let tag = ids.len() as u32 + 1;
            let col = rgb_of(c.color);
            let o = SkinOpt {
                skin: prep_px::draw::skin_id(&c.skin),
                c: col,
                v: abiti_v(&c.abiti),
                // da fermo non muove le gambe né le ruote
                fr: (v <= 0.0).then_some(0),
                big: true,
                a: 0.45,
                tag,
                ..Default::default()
            };
            if let Some(it) = skin_item(&cam, a.x, a.y, 0.0, a.h, o) {
                items.push(it);
                ids.push(("ieri".into(), "ieri".into(), col, false, None, "I".into()));
            }
        }
        fx::items(&cam, &fxc, t, &mut items);
        let drawn = draw_all(&mut p.frame, w, &cam, &mut p.cache, &mut items, t);
        fx::overlays(&mut p.frame, &cam, &fxc, &drawn, t);
        if let Some(u) = iu {
            intro::overlay(&mut p.frame, &mut p.cockpit, my_skin, my_col, my_abiti, u, t, &cam, w.sky);
            if u < intro::FADE {
                intro::dither(&mut p.frame, 1.0 - u / intro::FADE);
            } else if u > intro::DUR - intro::FADE {
                intro::dither(&mut p.frame, (u - (intro::DUR - intro::FADE)) / intro::FADE);
            }
        } else if let Some(e) = p.intro_end {
            let v = now.duration_since(e).as_secs_f64();
            if v < intro::FADE {
                intro::dither(&mut p.frame, 1.0 - v / intro::FADE);
            } else {
                p.intro_end = None;
            }
        }
        let drawn = if iu.is_some() { vec![] } else { drawn };
        fade_bottom(&mut p.frame.px, aw, ah, fade, fade_c);
        // nel buffer i byte sono già r, g, b, a
        let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(aw as u32, ah as u32);
        for (d, s) in buf.make_mut_slice().iter_mut().zip(&p.frame.px) {
            let [r, g, b, _] = s.to_le_bytes();
            *d = Rgba8Pixel::new(r, g, b, 255);
        }
        let kl = (k / sf) as f32;
        let tags: Vec<PxTagVM> = drawn
            .iter()
            .filter_map(|d| {
                let (id, label, col, me, photo, initial) = ids.get((d.tag as usize).checked_sub(1)?)?;
                Some(PxTagVM {
                    id: ss(id),
                    label: ss(label),
                    has_photo: photo.is_some(),
                    photo: photo.clone().unwrap_or_default(),
                    initial: ss(initial),
                    color: slint::Color::from_argb_encoded(0xff00_0000 | col),
                    me: *me,
                    x: d.x as f32 * kl,
                    y: d.bounds().1 as f32 * kl,
                })
            })
            .collect();
        let tm = p.tags.clone();
        while tm.row_count() > tags.len() {
            tm.remove(tm.row_count() - 1);
        }
        for (i, tg) in tags.into_iter().enumerate() {
            if i < tm.row_count() {
                if tm.row_data(i).as_ref() != Some(&tg) {
                    tm.set_row_data(i, tg);
                }
            } else {
                tm.push(tg);
            }
        }
        // regolatore: se un quadro costa troppo, pixel più grossi; poi metà dei quadri
        let ms = t_start.elapsed().as_secs_f64() * 1000.0;
        // (i quadri della prima persona non contano: la prima volta si disegna il mezzo da dentro)
        if iu.is_none() {
            p.avg = if p.good < 3 { ms } else { p.avg * 0.9 + ms * 0.1 };
        }
        p.good += 1;
        let mut retime = false;
        if iu.is_none() && p.good > 20 && p.avg > 24.0 {
            if p.extra < 2 {
                p.extra += 1;
            } else if !p.slow {
                p.slow = true;
                retime = true;
            }
            p.avg = 12.0;
        }
        let good = p.good;
        st.set_px_k(kl);
        if fresh {
            st.set_px_tags(ModelRc::from(tm));
        }
        st.set_px_frame(Image::from_rgba8(buf));
        if good == GOOD {
            let mut s = self.store.settings();
            s.px_guard = false;
            let _ = self.store.save_settings(&s);
        }
        if reduce {
            // animazioni ridotte: un solo quadro fermo (si ridisegna al prossimo segnale)
            self.px_timer.stop();
        } else if retime {
            self.px_timer.stop();
            self.px_timer.start(TimerMode::Repeated, Duration::from_millis(66), || with_ctrl(|c| c.px_tick()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fade_bottom;

    #[test]
    fn sfuma_solo_in_fondo_e_chiude_col_colore() {
        let (w, h) = (8, 10);
        let mut px = vec![1u32; w * h];
        fade_bottom(&mut px, w, h, 4, 7);
        // sopra la fascia niente cambia
        assert!(px[..(h - 4) * w].iter().all(|p| *p == 1));
        // l'ultima riga è tutta del colore della card
        assert!(px[(h - 1) * w..].iter().all(|p| *p == 7));
        // più si scende più quadretti
        let n = |y: usize| px[y * w..(y + 1) * w].iter().filter(|p| **p == 7).count();
        assert!(n(h - 4) <= n(h - 3) && n(h - 3) <= n(h - 2) && n(h - 2) <= n(h - 1));
        // nessuna fascia: niente cambia; fascia più alta del quadro: si ferma al quadro
        let mut q = vec![1u32; w * h];
        fade_bottom(&mut q, w, h, 0, 7);
        assert!(q.iter().all(|p| *p == 1));
        fade_bottom(&mut q, w, h, 99, 7);
        assert!(q[(h - 1) * w..].iter().all(|p| *p == 7));
    }
}
