//! Il profilo di un compagno (Squadra): il suo pilota in posa accanto al suo mezzo sul circuito
//! del giorno, col dito che gira la cinepresa, e sotto i suoi numeri.

use super::group::fmt_mult;
use super::group::fmt_tile;
use super::pixel::{env_of, fade_bottom, sky_now};
use super::*;
use crate::{ProfRowVM, SkinVM};
use prep_core::group::{live, Clock, State, Status};
use prep_px::draw::skin_id;
use prep_px::models::abiti::{self, Abiti};
use prep_px::models::{cadence, NAMES, SKINS};
use prep_px::posa::{Chi, Fuoco, Mira, Palco, Quadro, AZ0, EL, EL0};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Radianti per pixel trascinato, come nell'armadietto.
const TURN: f64 = 0.012;
const TILT: f64 = 0.006;
/// Quanto ci mette la cinepresa ad avvicinarsi.
const VOLO: f64 = 0.38;
/// Fotogrammi del saluto.
const SALUTO: u32 = 30;
/// Se un quadro intero costa più di questi millisecondi, mentre tutto si muove si disegna a metà
/// risoluzione, come la gara; si torna all'intera solo sotto il secondo valore.
const LENTO: (f64, f64) = (14.0, 9.0);
/// Quanto costa un quadro intero rispetto a uno a metà (misurato).
const META: f64 = 3.0;
/// Fra un quadro e l'altro, mentre il dito gira.
const QUADRO: Duration = Duration::from_millis(16);
/// Dopo l'ultimo movimento del dito, quando si torna alla posa a piena risoluzione.
const FERMO: Duration = Duration::from_millis(150);

/// Il palco del profilo aperto.
pub(super) struct Posa {
    id: String,
    chi: Chi,
    vivo: bool,
    palco: Palco,
    az: f64,
    el: f64,
    fuoco: Fuoco,
    corre: bool,
    /// da dove parte e quando è partita la cinepresa
    da: Option<(Mira, Instant)>,
    mira: Option<Mira>,
    inizio: Instant,
    /// fotogramma in cui comincia il saluto
    saluto: u32,
    /// media dei millisecondi di un quadro da ridisegnare per intero
    ms: f64,
    meta: bool,
    /// ultimo movimento del dito, e se il quadro che lo mostra è già in arrivo
    girato: Option<Instant>,
    in_arrivo: bool,
    /// quando è cominciato l'ultimo quadro
    quadro: Instant,
}

impl Posa {
    fn f(&self) -> u32 {
        (self.inizio.elapsed().as_secs_f64() * 24.0) as u32
    }
    /// Cambia inquadratura: la cinepresa parte da dov'è adesso.
    fn vai(&mut self) {
        self.da = self.mira.map(|m| (m, Instant::now()));
    }
}

/// «Visto ieri 23:10», «Visto lunedì», «Visto 3/11».
fn visto(seen: i64, now: chrono::DateTime<Local>) -> String {
    const GIORNI: [&str; 7] = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"];
    let Some(d) = chrono::DateTime::from_timestamp(seen, 0).filter(|_| seen > 0).map(|d| d.with_timezone(&Local))
    else {
        return "Non collegato".into();
    };
    match (now.date_naive() - d.date_naive()).num_days() {
        ..=0 => format!("Visto alle {}", d.format("%H:%M")),
        1 => format!("Visto ieri {}", d.format("%H:%M")),
        2..=6 => format!("Visto {}", GIORNI[chrono::Datelike::weekday(&d).num_days_from_monday() as usize]),
        _ => format!("Visto {}", d.format("%-d/%m")),
    }
}

/// Su cosa sta lavorando, da «Quiz · Chimica»; vuoto se è una materia nascosta.
fn materia(doing: &str) -> &str {
    let m = doing.split_once(" · ").map_or(doing, |(_, m)| m);
    if m == agenda::HIDDEN {
        ""
    } else {
        m
    }
}

impl Ctrl {
    pub(super) fn profile_open(&mut self, id: &str) {
        self.profile_sel = (!id.is_empty()).then(|| id.to_string());
        self.heat_back[2] = 0;
        self.refresh_group();
    }

    /// Profilo di un membro (o il proprio): palco, stato, studio, abiti, numeri di oggi e mappa di
    /// calore. Quello che manca non compare.
    pub(super) fn refresh_profile(&mut self, all: &[(String, Status, bool, i64)], ck: &Clock) {
        let found = self.profile_sel.as_ref().and_then(|pid| all.iter().find(|(id, _, _, _)| id == pid)).cloned();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let Some((id, s, on, seen)) = found else {
            self.profile_sel = None;
            self.posa = None;
            st.set_profile_open(false);
            // la gara riparte
            st.set_pf_cover(false);
            return;
        };
        let me = id == self.user_id();
        let (t, w, m, _) = live(&s, ck);
        let prof = s.prof.clone().unwrap_or_default();
        let ab = Abiti::leggi(&s.abiti);
        let c = s.color & 0xff_ffff;
        let skin = skin_id(&s.skin);
        let in_pista = on && s.state == State::Studying;

        let mut sub = vec![SKINS.iter().position(|k| *k == skin).map_or("", |i| NAMES[i]).to_string()];
        if in_pista {
            sub.push(materia(&s.doing).to_string());
            if s.mult > 1.0 {
                sub.push(format!("×{}", fmt_mult(s.mult)));
            }
        }
        sub.retain(|x| !x.is_empty());
        let (kind, stato) = match (on, s.state) {
            (false, _) => (0, visto(seen, Local::now())),
            (true, State::Studying) => (1, "In pista".to_string()),
            (true, State::Pause) => (2, "Pit stop".to_string()),
            (true, State::Idle) => (3, "Al paddock".to_string()),
        };
        let mut rows: Vec<(&str, String)> = vec![];
        if prof.goals_total > 0 {
            rows.push(("Obiettivi di oggi", format!("{} su {}", prof.goals_done, prof.goals_total)));
        }
        if prof.reps_week > 0 {
            rows.push(("Ripassi in settimana", prof.reps_week.to_string()));
        }
        let oggi = s.day == ck.today.format("%Y-%m-%d").to_string();
        if oggi && !s.pits.is_empty() {
            rows.push(("Pit stop oggi", format!("{} · {}", s.pits.len(), fmt_tile(s.pits.iter().sum()))));
        }
        let photo = self.photo_image(&s.photo.clone());
        st.set_profile_id(ss(&id));
        st.set_profile_me(me);
        st.set_profile_name(ss(if me { format!("{} (tu)", s.name) } else { s.name.clone() }));
        st.set_profile_has_photo(photo.is_some());
        st.set_profile_photo(photo.unwrap_or_default());
        st.set_profile_initial(ss(s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()));
        st.set_profile_color(slint::Color::from_argb_encoded(0xff00_0000 | s.color));
        st.set_profile_sub(ss(sub.join(" · ")));
        st.set_profile_kind(kind);
        st.set_profile_state(ss(stato));
        let tempi = if t + w + m > 0 { vec![fmt_tile(t), fmt_tile(w), fmt_tile(m)] } else { vec![] };
        if let Some(m) = sync_model(st.get_profile_times(), tempi.iter().map(ss).collect::<Vec<_>>()) {
            st.set_profile_times(m);
        }
        let rows = rows.into_iter().map(|(k, v)| ProfRowVM { label: ss(k), value: ss(v) }).collect::<Vec<_>>();
        if let Some(m) = sync_model(st.get_profile_rows(), rows) {
            st.set_profile_rows(m);
        }
        match s.hist.as_ref().map(|h| h.on(ck.today)) {
            Some(h) => {
                let hm = group::heat_month(&h, ck.today, self.heat_back[2]);
                if let Some(m) = sync_model(st.get_profile_heat(), hm.cells) {
                    st.set_profile_heat(m);
                }
                st.set_profile_heat_title(ss(hm.title));
                st.set_profile_heat_prev(hm.can_prev);
            }
            None => {
                if let Some(m) = sync_model(st.get_profile_heat(), Vec::new()) {
                    st.set_profile_heat(m);
                }
            }
        }
        st.set_profile_heat_next(self.heat_back[2] > 0);
        st.set_profile_racing(in_pista);
        st.set_profile_following(self.cam_other.as_deref() == Some(id.as_str()));

        // il palco si rifà solo se cambia chi c'è sopra
        let stesso = self.posa.as_ref().is_some_and(|p| p.id == id);
        let uguale =
            stesso && self.posa.as_ref().is_some_and(|p| (p.chi.skin, p.chi.c, p.chi.v) == (skin, c, ab.variante()));
        if !uguale {
            st.set_profile_caps(model(capi(ab, c)));
            let chi = Chi::new(skin, c, ab.variante());
            match self.posa.as_mut().filter(|_| stesso) {
                Some(p) => {
                    p.chi = chi;
                    p.mira = None;
                }
                None => {
                    self.posa = Some(Posa {
                        id,
                        chi,
                        vivo: on,
                        palco: Palco::new(env_of(self.circuit_shown.unwrap_or(0)), sky_now()),
                        az: AZ0,
                        el: EL0,
                        fuoco: Fuoco::Tutti,
                        corre: false,
                        da: None,
                        mira: None,
                        inizio: Instant::now(),
                        saluto: 6,
                        ms: 0.0,
                        meta: false,
                        girato: None,
                        in_arrivo: false,
                        quadro: Instant::now(),
                    });
                    st.set_pf_run(false);
                }
            }
        }
        if let Some(p) = self.posa.as_mut() {
            p.vivo = on;
        }
        st.set_profile_open(true);
        if !uguale {
            self.posa_draw(false);
        }
    }

    /// Il dito gira la cinepresa. Gli eventi arrivano molto più fitti dei quadri: qui si segna solo
    /// dove guardare, e si disegna una volta per tutti quelli arrivati nel frattempo.
    pub(super) fn posa_turn(&mut self, dx: f32, dy: f32) {
        let Some(p) = &mut self.posa else { return };
        p.az -= dx as f64 * TURN;
        p.el = (p.el + dy as f64 * TILT).clamp(EL.0, EL.1);
        p.girato = Some(Instant::now());
        if !std::mem::replace(&mut p.in_arrivo, true) {
            slint::Timer::single_shot(QUADRO.saturating_sub(p.quadro.elapsed()), || {
                with_ctrl(|c| {
                    if c.posa.as_mut().is_some_and(|p| std::mem::take(&mut p.in_arrivo)) {
                        c.posa_draw(true);
                    }
                })
            });
        }
    }

    /// Il respiro della posa e la corsa; mentre il dito gira ci pensa [`Ctrl::posa_turn`].
    pub(super) fn posa_tick(&mut self) {
        let si = |p: &Posa| {
            let gira = p.girato.is_some_and(|t| t.elapsed() < FERMO);
            !p.in_arrivo && (!gira || p.corre || p.da.is_some_and(|d| d.1.elapsed().as_secs_f64() < VOLO))
        };
        if self.posa.as_ref().is_some_and(si) {
            self.posa_draw(false);
        }
    }

    /// Un tocco sul pilota o sul mezzo ci avvicina; un altro torna indietro. Chi è collegato saluta.
    pub(super) fn posa_tap(&mut self, x: f32, y: f32) {
        if let Some(p) = self.posa.as_mut().filter(|p| !p.corre) {
            p.fuoco = if p.fuoco == Fuoco::Tutti { p.palco.tocco(x as f64, y as f64) } else { Fuoco::Tutti };
            if p.fuoco == Fuoco::Pilota {
                p.saluto = p.f();
            }
            p.vai();
        }
        self.posa_draw(false);
    }

    pub(super) fn posa_mode(&mut self, corre: bool) {
        if let Some(p) = &mut self.posa {
            p.corre = corre;
            p.fuoco = Fuoco::Tutti;
            p.vai();
        }
        self.ui().global::<AppState>().set_pf_run(corre);
        self.posa_draw(false);
    }

    /// Disegna il palco. `gira`: il dito lo sta girando.
    pub(super) fn posa_draw(&mut self, gira: bool) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let (w, h) = (st.get_pf_w() as f64, st.get_pf_h() as f64);
        let fermo = ui.global::<crate::Motion>().get_reduce();
        let Some(p) = &mut self.posa else { return };
        if w < 80.0 || h < 80.0 {
            return;
        }
        let meta = Mira::new(&p.chi, w, h, p.fuoco, p.corre);
        let (mira, vola) = match p.da {
            Some((da, t)) if !fermo && t.elapsed().as_secs_f64() < VOLO => {
                let u = t.elapsed().as_secs_f64() / VOLO;
                (da.verso(meta, 1.0 - (1.0 - u).powi(3)), true)
            }
            _ => (meta, false),
        };
        p.mira = Some(mira);
        let f = if fermo { 0 } else { p.f() };
        let muove = gira || p.corre || vola;
        p.meta = p.ms > if p.meta { LENTO.1 } else { LENTO.0 };
        let k = if muove && p.meta { 0.5 } else { 1.0 };
        let q = Quadro {
            w,
            h,
            k,
            az: p.az,
            el: p.el,
            mira,
            f,
            passo: cadence(p.chi.skin) * 0.7,
            corre: p.corre,
            saluta: p.vivo && !fermo && f.wrapping_sub(p.saluto) < SALUTO,
            vivo: p.vivo && !fermo,
        };
        let t = Instant::now();
        p.quadro = t;
        p.palco.disegna(&p.chi, &q);
        // da fermi lo sfondo si riusa: conta solo il primo quadro
        if muove || p.ms == 0.0 {
            let ms = t.elapsed().as_secs_f64() * 1000.0 * if k < 1.0 { META } else { 1.0 };
            p.ms = if p.ms == 0.0 { ms } else { p.ms * 0.8 + ms * 0.2 };
        }
        let c = st.get_pf_bg();
        let fr = &mut p.palco.frame;
        // si sfuma su una copia: il palco tiene il suo sfondo pulito
        let mut px = fr.px.clone();
        let sfondo = u32::from_le_bytes([c.red(), c.green(), c.blue(), 255]);
        fade_bottom(&mut px, fr.w, fr.h, (7.0 * k).ceil() as usize, sfondo);
        let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(fr.w as u32, fr.h as u32);
        for (d, s) in buf.make_mut_slice().iter_mut().zip(&px) {
            let [r, g, b, _] = s.to_le_bytes();
            *d = Rgba8Pixel::new(r, g, b, 255);
        }
        st.set_pf_img(Image::from_rgba8(buf));
        // in posa bastano sei quadri al secondo; il saluto ne vuole di più
        st.set_pf_ms(if vola || p.corre || q.saluta { 42 } else { 166 });
        // con le animazioni ridotte niente tornerebbe a piena risoluzione da solo
        if gira && fermo && k < 1.0 {
            slint::Timer::single_shot(FERMO + QUADRO, || with_ctrl(|c| c.posa_tick()));
        }
    }
}

/// I capi scelti, col loro ritratto; quelli di serie non si mostrano.
fn capi(ab: Abiti, c: u32) -> Vec<SkinVM> {
    let (w, h) = abiti::RITRATTO;
    (0..=abiti::CAPELLI)
        .filter(|p| ab.capi[*p] > 0)
        .filter_map(|p| {
            let (id, nome) = abiti::CAPI[p].get(ab.capi[p] as usize)?;
            let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
            for (d, x) in buf.make_mut_slice().iter_mut().zip(abiti::ritratto(ab, p, c)) {
                *d = Rgba8Pixel::new((x >> 16) as u8, (x >> 8) as u8, x as u8, (x >> 24) as u8);
            }
            Some(SkinVM { id: ss(id), name: ss(nome), img: Image::from_rgba8(buf), sel: false })
        })
        .collect()
}
