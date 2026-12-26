//! Modalità concentrazione (Android).

use super::*;

/// Righe dell'elenco delle app mostrate senza ricerca.
const FOCUS_ROWS: usize = 40;
/// dopo un aggiornamento dell'app: secondi per far ripartire il blocco, poi si chiude senza malus
const FOCUS_RESUME_SECS: i64 = 15;

impl Ctrl {
    // ---------- modalità concentrazione (Android) ----------

    /// Durate proposte (minuti); la più lunga è anche il massimo.
    const FOCUS_CHOICES: [u32; 5] = [25, 50, 90, 120, 180];
    /// Durata massima di un blocco (anche allungandolo): 12 ore da adesso.
    pub(super) const FOCUS_MAX_MIN: u32 = 720;

    /// Il blocco per il servizio (Android) o il controllo sul computer: fine, app permesse e se
    /// al pit stop le altre app sono libere («Non disturbare» è sempre quello delle impostazioni).
    fn focus_json(&self, until_ms: i64, allowed: &[String], pit_free: bool) -> String {
        let set = self.store.settings();
        let (session, armed) = self.focus_native();
        serde_json::json!({
            "until": until_ms, "allowed": allowed, "pit_free": pit_free, "dnd": set.focus_dnd,
            "session": session, "armed": armed,
        })
        .to_string()
    }

    /// Rimanda il blocco in corso (allungato, ripreso, «Non disturbare» cambiato): app permesse e
    /// pit stop restano quelli con cui è partito; le impostazioni valgono dal prossimo.
    fn focus_resend(&self, until_ms: i64) {
        let set = self.store.settings();
        let state = crate::focus::state().unwrap_or_default();
        let (allowed, pit_free) = prep_core::focusblock::rules(&state, &set.focus_allowed, set.focus_pit_free);
        crate::focus::start(&self.focus_json(until_ms, &allowed, pit_free));
    }

    /// Punti di oggi e in tutto di TUTTI i propri dispositivi (qui anche quelli della sessione in
    /// corso): il malus di una concentrazione unita si misura su quelli, anche se la sessione è
    /// sull'altro dispositivo.
    pub(super) fn focus_points(&mut self, now: i64) -> (f64, f64) {
        let st = self.my_group_status(now, false);
        let day = chrono::Local::now().date_naive();
        let all = self.study_log.combined().points(day);
        let own = self.study_log.points(day);
        (st.pts[0] + all[0] - own[0], st.pts[3] + all[3] - own[3])
    }

    /// Stato della sessione per il blocco nativo (0 ferma, 1 in pista, 2 ai box) e se resta armato
    /// dopo la scadenza. Con una sessione qui, la sua; senza (concentrazione unita a quella di un
    /// altro proprio dispositivo) quella dell'altro; senza nessuna sessione ma con il blocco già
    /// in corso (dopo «Termina» qui o di là) quello che c'è: «+15′» o l'interruttore dei box non
    /// devono riarmarlo. Solo un blocco nuovo parte in pista.
    fn focus_native(&self) -> (i32, bool) {
        use prep_core::group::State;
        let code = |s: State| if s == State::Pause { 2 } else { 1 };
        if self.shown_state() != State::Idle {
            return (code(self.shown_state()), true);
        }
        let now = Self::now_secs();
        if self.twin_active(now) {
            return (self.twin.as_ref().map(|t| code(t.1)).unwrap_or(1), true);
        }
        if self.focus_on {
            if let Some(j) = crate::focus::state().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
                return (j["session"].as_i64().unwrap_or(0) as i32, j["armed"].as_bool().unwrap_or(false));
            }
        }
        (1, true)
    }

    /// Interruttore «Al pit stop le altre app sono libere»: si ricorda e vale dal
    /// prossimo blocco (in quello in corso basterebbe un tocco per aggirarlo).
    pub(super) fn focus_set_pit_free(&mut self, v: bool) {
        let mut s = self.store.settings();
        s.focus_pit_free = v;
        let _ = self.store.save_settings(&s);
        self.ui().global::<AppState>().set_focus_pit_free(v);
    }

    /// Interruttore «Non disturbare durante il blocco»: si ricorda e vale subito. Su Android,
    /// senza l'accesso a «Non disturbare», si apre la schermata per darlo.
    pub(super) fn focus_set_dnd(&mut self, v: bool) {
        let mut s = self.store.settings();
        s.focus_dnd = v;
        let _ = self.store.save_settings(&s);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_focus_dnd(v);
        if v && cfg!(target_os = "android") && !st.get_focus_dnd_ok() {
            crate::focus::permission("dnd");
        }
        let until = self.local_focus_until();
        if until > 0 {
            self.focus_resend(until * 1000);
        }
    }

    pub(super) fn focus_minutes(&self) -> u32 {
        let m = self.store.settings().focus_minutes;
        // durate rapide o una scelta con il cursore («Altro»): da 5 minuti a 12 ore
        if Self::FOCUS_CHOICES.contains(&m) || (5..=Self::FOCUS_MAX_MIN).contains(&m) {
            m
        } else {
            50
        }
    }

    /// Durante il blocco: «+15′» lo allunga (accorciarlo no: non si annulla prima della scadenza).
    pub(super) fn focus_extend(&mut self, minutes: i64) {
        let Some(j) = crate::focus::state().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
            return;
        };
        if !j["active"].as_bool().unwrap_or(false) {
            return;
        }
        let now = Utc::now().timestamp_millis();
        let until = j["until"].as_i64().unwrap_or(0).max(now) + minutes * 60_000;
        if until - now > Self::FOCUS_MAX_MIN as i64 * 60_000 {
            self.toast("La concentrazione arriva al massimo a 12 ore da adesso");
            return;
        }
        self.focus_resend(until);
        self.toast(format!("Concentrazione allungata di {minutes} minuti"));
        self.refresh_focus();
    }

    /// Permessi, stato del blocco e lanciatore delle app permesse.
    pub(super) fn refresh_focus(&mut self) {
        if !crate::focus::available() {
            return;
        }
        let Some(j) = crate::focus::state().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
            return;
        };
        let usage = j["usage"].as_bool().unwrap_or(false);
        let overlay = j["overlay"].as_bool().unwrap_or(false);
        let restricted = j["restricted"].as_bool().unwrap_or(false);
        // accesso a «Non disturbare» (Android; sul computer non serve)
        let dnd_ok = j["dnd_ok"].as_bool().unwrap_or(true);
        let active = j["active"].as_bool().unwrap_or(false);
        let until = j["until"].as_i64().unwrap_or(0);
        let now_ms = Utc::now().timestamp_millis();
        // nel foglio le app scelte per il prossimo blocco, nel lanciatore quelle del blocco in corso
        let picked = self.store.settings().focus_allowed;
        let allowed: Vec<String> = if active {
            j["allowed"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default()
        } else {
            picked.clone()
        };
        if self.focus_apps.is_empty() && active {
            self.load_focus_apps();
        }
        let minutes = self.focus_minutes();
        let confirm = self.focus_confirm.is_some_and(|t| t.elapsed() < Duration::from_secs(6));
        if !confirm {
            self.focus_confirm = None;
        }
        let hm = |ms: i64| {
            chrono::DateTime::from_timestamp_millis(ms)
                .map(|d| d.with_timezone(&Local).format("%H:%M").to_string())
                .unwrap_or_default()
        };
        let vm = |p: &String, l: &String, i: &Option<slint::Image>, on: bool| FocusAppVM {
            pkg: ss(p),
            label: ss(l),
            has_icon: i.is_some(),
            icon: i.clone().unwrap_or_default(),
            allowed: on,
        };
        let q = self.focus_query.trim().to_lowercase();
        // in ordine alfabetico; senza ricerca le permesse più le prime FOCUS_ROWS altre (ognuna
        // con la sua icona: centinaia di righe rallentavano l'apertura), le altre cercandole
        let matching: Vec<FocusAppVM> = self
            .focus_apps
            .iter()
            .filter(|(p, l, _)| q.is_empty() || l.to_lowercase().contains(&q) || p.to_lowercase().contains(&q))
            .map(|(p, l, i)| vm(p, l, i, picked.contains(p)))
            .collect();
        let mut others = 0;
        let mut hidden = 0;
        let all: Vec<FocusAppVM> = matching
            .into_iter()
            .filter(|a| {
                if a.allowed || !q.is_empty() {
                    return true;
                }
                others += 1;
                if others > FOCUS_ROWS {
                    hidden += 1;
                }
                others <= FOCUS_ROWS
            })
            .collect();
        let chosen: Vec<FocusAppVM> =
            self.focus_apps.iter().filter(|(p, _, _)| allowed.contains(p)).map(|(p, l, i)| vm(p, l, i, true)).collect();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_focus_usage_ok(usage);
        st.set_focus_restricted(restricted && !usage);
        st.set_focus_overlay_ok(overlay);
        st.set_focus_dnd_ok(dnd_ok);
        st.set_focus_active(active);
        if !active && st.get_focus_dock_open() {
            // blocco finito con il foglio della plancia aperto: si chiude con lui
            st.set_focus_dock_open(false);
            st.set_sheet_open(false);
        }
        // blocco registrato nel registro di studio: rotto prima della fine = malus
        // `focus_on` va aggiornato prima: se il blocco è appena scaduto all'avvio offline,
        // `focus_end` deve vedere `focus_on == true` per aprire `Dialog::TwinStop` (B3)
        self.focus_on = active;
        let warn = self.focus_watch(active, until, now_ms);
        st.set_focus_break_warn(ss(warn));
        // conto alla rovescia del blocco a tempo
        let left = if active && until > now_ms { (until - now_ms + 999) / 1000 } else { 0 };
        st.set_focus_left(ss(if left == 0 {
            String::new()
        } else if left >= 3600 {
            format!("{}:{:02}:{:02}", left / 3600, (left % 3600) / 60, left % 60)
        } else {
            format!("{:02}:{:02}", left / 60, left % 60)
        }));
        // quanto dura il blocco in corso: dal sistema, dal registro (Android) o dalla scelta
        let logged = self.study_log.focus.as_ref().map(|b| b.until - b.start).unwrap_or(0);
        let total = [j["total"].as_i64().unwrap_or(0), logged, minutes as i64 * 60];
        let total = total.into_iter().find(|t| *t > 0).unwrap_or(0);
        st.set_focus_left_frac(if total > 0 { (left as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 });
        st.set_focus_minutes(minutes as i32);
        st.set_focus_pit_free(self.store.settings().focus_pit_free);
        st.set_focus_dnd(self.store.settings().focus_dnd);
        let until_label = if active && until > now_ms {
            format!("blocco fino alle {}", hm(until))
        } else if active {
            "blocco fino a «Termina»".to_string()
        } else {
            format!("fino alle {}", hm(now_ms + minutes as i64 * 60_000))
        };
        st.set_focus_until_short(ss(until_label.trim_start_matches("blocco ")));
        st.set_focus_until_label(ss(until_label));
        st.set_focus_confirm(confirm);
        st.set_focus_confirm_text(ss(format!(
            "Conferma: blocco fino alle {} (non si annulla)",
            hm(now_ms + minutes as i64 * 60_000)
        )));
        #[cfg(target_os = "linux")]
        self.focus_pill_update(active, &j, &allowed);
        // gli elenchi si aggiornano sul posto: solo le righe cambiate (niente sfarfallii ogni secondo)
        st.set_focus_apps_hidden(hidden);
        if let Some(m) = sync_model(st.get_focus_apps(), all) {
            st.set_focus_apps(m);
        }
        if let Some(m) = sync_model(st.get_focus_launcher(), chosen) {
            st.set_focus_launcher(m);
        }
    }

    /// Computer: pillola flottante in basso a destra dello schermo mentre la concentrazione è
    /// attiva (tempo, gara, app permesse, avviso per le app non permesse).
    #[cfg(target_os = "linux")]
    fn focus_pill_update(&mut self, active: bool, j: &serde_json::Value, allowed: &[String]) {
        use slint::ComponentHandle;
        if !crate::focus::desktop() || !active {
            if let Some(p) = self.focus_pill.take() {
                let _ = p.hide();
            }
            return;
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        if self.focus_pill.is_none() {
            let Ok(p) = crate::FocusPill::new() else { return };
            let weak = ui.as_weak();
            p.on_open_app(move || {
                if let Some(ui) = weak.upgrade() {
                    let _ = ui.show();
                }
            });
            p.on_toggle_pit(|| {
                with_ctrl(|c| {
                    let next = if c.shown_state() == prep_core::group::State::Studying {
                        prep_core::group::State::Pause
                    } else {
                        prep_core::group::State::Studying
                    };
                    c.study_set(next);
                })
            });
            let pw = p.as_weak();
            p.on_drag(move || {
                use i_slint_backend_winit::WinitWindowAccessor;
                let Some(p) = pw.upgrade() else { return };
                let _ = p.window().with_winit_window(|w| w.drag_window());
                // il rilascio del tasto lo riceve il sistema, non la finestra: senza questo la
                // zona di trascinamento restava «premuta» e catturava i clic successivi, così
                // pausa, stop e riduci a icona non rispondevano più
                let pw = p.as_weak();
                slint::Timer::single_shot(Duration::from_millis(0), move || {
                    use slint::platform::{PointerEventButton, WindowEvent};
                    if let Some(p) = pw.upgrade() {
                        let position = slint::LogicalPosition::new(-1.0, -1.0);
                        let w = p.window();
                        w.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
                        w.dispatch_event(WindowEvent::PointerExited);
                    }
                });
            });
            let pw = p.as_weak();
            p.on_minimize(move || {
                use i_slint_backend_winit::WinitWindowAccessor;
                if let Some(p) = pw.upgrade() {
                    let _ = p.window().with_winit_window(|w| w.set_minimized(true));
                }
            });
            // stessi colori dell'app (accento di sistema o scelto, chiaro/scuro)
            {
                let (src, dst) = (ui.global::<crate::M3>(), p.global::<crate::M3>());
                dst.set_dyn_light(src.get_dyn_light());
                dst.set_dyn_dark(src.get_dyn_dark());
                dst.set_dynamic(src.get_dynamic());
            }
            let _ = p.show();
            // in basso a destra dello schermo (dove il sistema lo permette: X11, KDE, wlroots);
            // la finestra di sistema nasce nel giro successivo del ciclo degli eventi
            let pw = p.as_weak();
            slint::Timer::single_shot(Duration::from_millis(200), move || {
                use i_slint_backend_winit::WinitWindowAccessor;
                let Some(p) = pw.upgrade() else { return };
                let _ = p.window().with_winit_window(|w| {
                    let m =
                        w.current_monitor().or_else(|| w.primary_monitor()).or_else(|| w.available_monitors().next());
                    if let Some(m) = m {
                        let k = w.scale_factor();
                        let (ms, mp) = (m.size(), m.position());
                        let (pw, ph) = ((380.0 * k) as i32, (212.0 * k) as i32);
                        let x = mp.x + ms.width as i32 - pw - (24.0 * k) as i32;
                        let y = mp.y + ms.height as i32 - ph - (64.0 * k) as i32;
                        w.set_outer_position(i_slint_backend_winit::winit::dpi::PhysicalPosition::new(x, y));
                    }
                });
                // KDE (anche su Wayland): posizione e «sempre sopra» li decide KWin
                crate::deskfocus::kwin_place();
            });
            self.focus_pill = Some(p);
        }
        let Some(p) = &self.focus_pill else { return };
        p.set_mode(st.get_theme_mode());
        p.set_time(st.get_focus_left());
        p.set_frac(st.get_focus_left_frac());
        let race = match self.shown_state() {
            prep_core::group::State::Studying => "in pista",
            prep_core::group::State::Pause => "pit stop",
            _ => "al paddock",
        };
        p.set_sub(ss(format!("{race} · {}", st.get_focus_until_label())));
        p.set_pit(self.shown_state() == prep_core::group::State::Pause);
        let names: Vec<&str> =
            self.focus_apps.iter().filter(|(id, _, _)| allowed.contains(id)).map(|(_, l, _)| l.as_str()).collect();
        p.set_apps(ss(if names.is_empty() {
            "Nessuna altra app permessa".to_string()
        } else {
            format!("{} permess{}", names.join(", "), if names.len() == 1 { "a" } else { "e" })
        }));
        p.set_warn(ss(j["warn"].as_str().unwrap_or_default()));
        p.set_warn_left(j["warn_left"].as_i64().unwrap_or(0) as i32);
    }

    /// Elenco delle app installate (con le icone), in background: su Android chiederlo al
    /// sistema e preparare le icone richiede tempo e prima bloccava l'apertura del foglio.
    /// Il foglio mostra subito l'ultimo elenco e si aggiorna quando arriva quello nuovo.
    pub(super) fn load_focus_apps(&mut self) {
        if self.focus_loading {
            return;
        }
        self.focus_loading = true;
        spawn_background(move || {
            use base64::Engine as _;
            type Px = slint::SharedPixelBuffer<slint::Rgba8Pixel>;
            let mut apps: Vec<(String, String, Option<Px>)> = crate::focus::apps()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|x| {
                    let p = x["p"].as_str()?.to_string();
                    let l = x["l"].as_str().unwrap_or(&p).to_string();
                    let icon = x["i"]
                        .as_str()
                        .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
                        .and_then(|b| crate::photo::to_pixels(&b));
                    Some((p, l, icon))
                })
                .collect();
            apps.sort_by_key(|a| a.1.to_lowercase());
            let _ = slint::invoke_from_event_loop(move || {
                with_ctrl(|c| {
                    c.focus_loading = false;
                    if !apps.is_empty() {
                        c.focus_apps =
                            apps.into_iter().map(|(p, l, i)| (p, l, i.map(slint::Image::from_rgba8))).collect();
                    }
                    c.refresh_focus();
                })
            });
        });
    }

    /// Si aprono le voci del pulsantino: i nomi delle app per la conferma, l'ora di fine giusta.
    pub(super) fn focus_prepare(&mut self) {
        if self.focus_apps.is_empty() {
            self.load_focus_apps();
        }
        self.refresh_focus();
    }

    /// Ricerca per nome (o pacchetto) tra le app da permettere.
    pub(super) fn focus_search(&mut self, q: &str) {
        self.focus_query = q.to_string();
        self.refresh_focus();
    }

    pub(super) fn focus_setup(&mut self, open: bool) {
        // nella web app la concentrazione non c'è (servirebbe un'altra logica: il browser non
        // vede né chiude le altre app)
        if open && !crate::focus::available() {
            self.toast("La concentrazione c'è nell'app per Android e per Linux, non qui");
            return;
        }
        self.ui().global::<AppState>().set_focus_open(open);
        if open {
            self.focus_query.clear();
            self.load_focus_apps();
        }
        self.focus_confirm = None;
        self.refresh_focus();
    }

    pub(super) fn focus_toggle(&mut self, pkg: &str) {
        let mut s = self.store.settings();
        if let Some(i) = s.focus_allowed.iter().position(|p| p == pkg) {
            s.focus_allowed.remove(i);
        } else {
            s.focus_allowed.push(pkg.to_string());
        }
        let _ = self.store.save_settings(&s);
        self.refresh_focus();
    }

    pub(super) fn focus_set_minutes(&mut self, m: i32) {
        let mut s = self.store.settings();
        s.focus_minutes = (m.clamp(5, Self::FOCUS_MAX_MIN as i32) as u32 / 5) * 5;
        let _ = self.store.save_settings(&s);
        self.focus_confirm = None;
        self.refresh_focus();
    }

    /// Avvia concentrazione e sessione di studio, dopo la conferma (non si annulla).
    /// Fine della concentrazione su questo dispositivo (secondi Unix), 0 se non è attiva.
    pub(super) fn local_focus_until(&self) -> i64 {
        crate::focus::state()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .filter(|j| j["active"].as_bool().unwrap_or(false))
            .and_then(|j| j["until"].as_i64())
            .map(|ms| ms / 1000)
            .unwrap_or(0)
    }

    /// Concentrazione attiva su un altro proprio dispositivo sentito di recente: quando finisce.
    pub(super) fn twin_focus_until(&self, now: i64) -> Option<i64> {
        // prove sul computer: un altro dispositivo finto in concentrazione per N minuti
        #[cfg(all(debug_assertions, not(target_os = "android"), not(target_arch = "wasm32")))]
        if let Some(m) = std::env::var("PREP_FAKE_TWIN_FOCUS").ok().and_then(|v| v.parse::<i64>().ok()) {
            return Some((now / 60 + m) * 60);
        }
        self.own_devs
            .values()
            .filter(|(s, at)| now - at < 35 && s.focus_until > now + 60)
            .map(|(s, _)| s.focus_until)
            .max()
    }

    /// Fine della concentrazione di un altro proprio dispositivo utilizzabile per allungare la
    /// nostra: solo fuori dalla finestra di sospensione dopo pausa/riprese e con `OwnSkew`
    /// confermato e fresco (`settled`).
    pub(super) fn twin_focus_extend_until(&self, now: i64) -> Option<i64> {
        if now < self.skew_hold_until {
            return None;
        }
        self.own_devs
            .iter()
            .filter(|(dev, (s, at))| {
                now - at < 35
                    && s.focus_until > now + 60
                    && self.own_skew.get(*dev).is_some_and(|sk| sk.settled(now, 60))
            })
            .map(|(_, (s, _))| s.focus_until)
            .max()
    }

    /// «Unisciti alla concentrazione» (mostrato se un altro proprio dispositivo ce l'ha attiva) e
    /// la fine allineata tra i propri dispositivi, nei due versi: «+15′» su quello che si è unito
    /// allunga anche la sessione madre, e viceversa (tra i propri dispositivi la concentrazione
    /// è una sola: l'altra c'è solo unendosi).
    pub(super) fn focus_follow_twin(&mut self, now: i64) {
        let twin = self.twin_focus_until(now);
        let label = match twin {
            Some(u) if !self.focus_on => {
                let t = chrono::DateTime::from_timestamp(u, 0)
                    .map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string());
                format!("fino alle {}", t.unwrap_or_default())
            }
            _ => String::new(),
        };
        // i nomi delle app servono alla conferma di «Unisciti», che parte con un tocco
        let nuova = !label.is_empty() && self.ui().global::<AppState>().get_focus_join_label().is_empty();
        if nuova && self.focus_apps.is_empty() {
            self.load_focus_apps();
        }
        self.ui().global::<AppState>().set_focus_join_label(ss(label));
        if !self.focus_on {
            self.focus_twin_session = -1;
            return;
        }
        // unita a quella di un altro proprio dispositivo (qui nessuna sessione): ai box di là,
        // ai box anche qui, così con «app libere ai box» il telefono si sblocca
        if self.shown_state() == prep_core::group::State::Idle && self.twin_active(now) {
            let v = self.focus_native().0;
            if v != self.focus_twin_session {
                self.focus_twin_session = v;
                crate::focus::session(v);
            }
        } else if self.shown_state() == prep_core::group::State::Idle
            && self.focus_twin_session != 0
            && self.twin.as_ref().is_some_and(|t| t.1 == prep_core::group::State::Idle && now - t.3 < 35)
            && self.focus_native().0 != 0
        {
            // «Termina» sull'altro dispositivo (anche mentre qui l'app era chiusa): anche qui la
            // sessione è finita (blocco fino alla scadenza, poi libero), come là
            self.focus_twin_session = 0;
            if self.joined_twin.take().is_some() {
                self.save_twin_state();
            }
            crate::focus::session(0);
        } else if self.shown_state() != prep_core::group::State::Idle {
            self.focus_twin_session = -1;
        }
        self.focus_clear_orphan(now);
        let Some(u) = self.twin_focus_extend_until(now) else { return };
        let mine = self.local_focus_until();
        if mine > 0 && u > mine + 30 && u - now <= Self::FOCUS_MAX_MIN as i64 * 60 {
            self.focus_resend(u * 1000);
            self.toast("Concentrazione allungata");
            self.refresh_focus();
        }
    }

    /// Concentrazione accodata a una sessione di un altro proprio dispositivo che è finita mentre
    /// qui l'app era chiusa (o di cui non si sa più nulla): il blocco nativo terrebbe la sessione
    /// «in pista» copiata da là e, scaduto il tempo, il telefono resterebbe bloccato senza fine.
    /// Senza una sessione qui, con il blocco scaduto e senza sentire l'altro dispositivo in pista
    /// per 40 secondi (il tempo di sentirlo, se c'è), la sessione nativa si azzera.
    fn focus_clear_orphan(&mut self, now: i64) {
        use prep_core::group::State;
        let orphan = self.shown_state() == State::Idle
            && !self.twin_active(now)
            && crate::focus::state().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).is_some_and(
                |j| j["session"].as_i64().unwrap_or(0) != 0 && j["until"].as_i64().unwrap_or(0) / 1000 <= now,
            );
        if !orphan {
            self.focus_orphan_since = 0;
            return;
        }
        if self.focus_orphan_since == 0 {
            self.focus_orphan_since = now;
        } else if now - self.focus_orphan_since >= 40 {
            self.focus_orphan_since = 0;
            self.focus_twin_session = 0;
            if self.joined_twin.take().is_some() {
                self.save_twin_state();
            }
            crate::focus::session(0);
            self.toast("Concentrazione finita");
            self.refresh_focus();
        }
    }

    /// Il blocco nel registro di studio: annotato mentre è attivo, chiuso alla scadenza; se non
    /// è più attivo prima della sua fine è stato rotto a forza (app chiusa a forza, permessi
    /// tolti, dati cancellati…): malus (vedi `StudyLog::focus_break`) e avviso. Restituisce,
    /// mentre è attivo, quanto costerebbe romperlo adesso.
    pub(super) fn focus_watch(&mut self, active: bool, until_ms: i64, now_ms: i64) -> String {
        let now = now_ms / 1000;
        let until = until_ms / 1000;
        let mut changed = false;
        // rotta a forza sull'altro proprio dispositivo (unito a questo, o questo unito a quello):
        // qui finisce anche il blocco, senza un secondo malus
        if let Some(at) = self.study_log.focus_broken_elsewhere() {
            self.study_log.focus_follow_break(at);
            let _ = self.study_log.save(&self.store.base);
            if active {
                crate::focus::stop();
            }
            self.focus_on = false;
            if self.joined_twin.take().is_some() {
                self.save_twin_state();
            }
            let ui = self.ui();
            ui.global::<AppState>().set_focus_dock_open(false);
            ui.global::<AppState>().set_sheet_open(false);
            self.group_send();
            self.open_dialog(
                Dialog::Notice,
                "Concentrazione interrotta",
                "Interrotta sull'altro tuo dispositivo: qui le app tornano libere.\n\nIl malus conta una volta sola: punti già tolti là e ×0,5 per 30 minuti su tutti i tuoi dispositivi.",
                "Ho capito",
            );
            return String::new();
        }
        if active {
            if self.study_log.focus.is_none() {
                // blocco già in corso (avviato prima di questa versione, o riaperto): da qui
                if until > now + 30 {
                    let total = self.focus_points(now).1;
                    self.study_log.focus_begin(now, until, total);
                    changed = true;
                }
            } else if until <= now {
                self.focus_end(now);
                changed = true;
            } else {
                // allungata (+15′, o come sull'altro dispositivo)
                if let Some(b) = self.study_log.focus.as_mut().filter(|b| until > b.until) {
                    b.until = until;
                    changed = true;
                }
                changed |= self.study_log.focus_alive(now);
            }
            // la versione dell'app che tiene il blocco (vedi `focus_cut_by_update`)
            changed |= self.study_log.focus_stamp(APP_VERSION);
            self.focus_resumed = None;
        } else if let Some(t) = self.focus_resumed.filter(|_| self.study_log.focus.is_some()) {
            // ripartito dopo un aggiornamento: si aspetta che il blocco nativo torni attivo
            if now - t < FOCUS_RESUME_SECS {
                return String::new();
            }
            // non è ripartito (permessi, sistema): si chiude senza malus, non è colpa di chi studia
            self.focus_resumed = None;
            self.focus_end(now);
            self.group_send();
            self.open_dialog(
                Dialog::Notice,
                "Concentrazione chiusa",
                "Dopo l'aggiornamento il blocco non è ripartito: chiuso senza malus.",
                "Ho capito",
            );
            return String::new();
        } else if self.study_log.focus_cut_by_update(now, APP_VERSION) {
            // l'aggiornamento dell'app ha spento il blocco: riparte fino alla stessa fine, niente malus
            // (niente refresh_focus qui: chiama questa funzione; il blocco si rilegge al giro dopo)
            let until = self.study_log.focus.as_ref().map(|b| b.until).unwrap_or(0);
            self.focus_resend(until * 1000);
            self.study_log.focus_stamp(APP_VERSION);
            let _ = self.study_log.save(&self.store.base);
            self.focus_resumed = Some(now);
            self.toast("Concentrazione ripresa");
            return String::new();
        } else if let Some(b) = self.study_log.focus.clone() {
            if now < b.until - 30 {
                self.study_flush(now);
                let (before, total) = self.focus_points(now);
                let lost = self.study_log.focus_break(now, total, &chrono::Local);
                let _ = self.study_log.save(&self.store.base);
                if self.joined_twin.take().is_some() {
                    self.save_twin_state();
                }
                self.group_send();
                self.open_dialog(
                    Dialog::Notice,
                    "Concentrazione interrotta",
                    &format!(
                        "Interrotta prima della fine.\n\nPunti di oggi: da {} a {} (−{}).\n×0,5 per 30 minuti.",
                        super::group::fmt_pts(before),
                        super::group::fmt_pts((before - lost).max(0.0)),
                        super::group::fmt_pts(lost)
                    ),
                    "Ho capito",
                );
                return String::new();
            }
            // finito (scadenza passata): niente malus, al più il bonus ricalcolato
            self.focus_end(now);
            changed = true;
        }
        if changed {
            let _ = self.study_log.save(&self.store.base);
        }
        match self.study_log.focus.clone() {
            Some(b) if active && until > now => {
                let (today, total) = self.focus_points(now);
                let lost = prep_core::group::break_penalty(&b, now, total).min(today.max(0.0));
                format!(
                    "Se la interrompi adesso: oggi da {} a {} punti e ×0,5 per 30 minuti.",
                    super::group::fmt_pts(today),
                    super::group::fmt_pts((today - lost).max(0.0))
                )
            }
            _ => String::new(),
        }
    }

    /// Fine del blocco: con la bandiera gialla e senza rientro in pista il bonus del blocco si
    /// ricalcola sulla parte fatta, e lo si dice.
    fn focus_end(&mut self, now: i64) {
        let before = self.my_group_status(now, false).pts[0];
        let lost = self.study_log.focus_done(now, &chrono::Local);
        let _ = self.study_log.save(&self.store.base);
        if lost > 0.0 {
            self.group_send();
            self.open_dialog(
                Dialog::Notice,
                "Bandiera gialla",
                &format!(
                    "Hai premuto «Termina» con il blocco attivo e non sei rientrato in pista: il bonus vale solo per la parte fatta.\n\nPunti di oggi: da {} a {} (−{}).",
                    super::group::fmt_pts(before),
                    super::group::fmt_pts((before - lost).max(0.0)),
                    super::group::fmt_pts(lost)
                ),
                "Ho capito",
            );
        } else if let Some((dev, since)) = self.twin_stoppable(now) {
            // accodati: qui il blocco è finito, ma la sessione resta aperta sull'altro proprio
            // dispositivo e là, dopo la scadenza, il blocco dura finché non la si termina
            self.open_dialog(
                Dialog::TwinStop(dev, since),
                "Concentrazione finita",
                "La sessione è ancora aperta sull'altro tuo dispositivo e là le app restano bloccate.\n\nLa termino anche là?",
                "Termina",
            );
        }
    }

    /// Si unisce alla concentrazione dell'altro proprio dispositivo: stessa fine, stessa sessione.
    pub(super) fn focus_join(&mut self) {
        let now = Self::now_secs();
        let Some(u) = self.twin_focus_until(now) else {
            self.toast("La concentrazione sull'altro dispositivo è già finita");
            return;
        };
        self.focus_join_until = Some(u * 1000);
        self.focus_start();
    }

    pub(super) fn focus_start(&mut self) {
        // un altro proprio dispositivo è già in pista: qui non parte niente di nuovo, ci si unisce
        // alla sua concentrazione (stessa fine) se è attiva
        if self.twin_active(Self::now_secs()) && self.shown_state() == prep_core::group::State::Idle {
            match (self.focus_join_until, self.twin_focus_until(Self::now_secs())) {
                (Some(_), _) => {}
                (None, Some(u)) => self.focus_join_until = Some(u * 1000),
                (None, None) => {
                    self.toast("Sei in pista su un altro dispositivo: qui puoi solo unirti alla sua concentrazione");
                    return;
                }
            }
        }
        let j: serde_json::Value =
            crate::focus::state().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if !j["usage"].as_bool().unwrap_or(false) || !j["overlay"].as_bool().unwrap_or(false) {
            // dal pulsantino: si apre il foglio dove si concedono
            self.focus_join_until = None;
            if !self.ui().global::<AppState>().get_focus_open() {
                self.focus_setup(true);
            }
            self.toast("Prima concedi «Accesso all'utilizzo» e «Mostra sopra altre app»");
            return;
        }
        // unendosi a un altro dispositivo: i minuti che mancano alla sua fine
        let minutes = match self.focus_join_until {
            Some(u) => ((u / 1000 - Self::now_secs()).max(60) as u32).div_ceil(60),
            None => self.focus_minutes(),
        };
        let set = self.store.settings();
        let names: Vec<String> = set
            .focus_allowed
            .iter()
            .map(|p| self.focus_apps.iter().find(|a| &a.0 == p).map(|a| a.1.clone()).unwrap_or_else(|| p.clone()))
            .collect();
        let end = chrono::Local::now() + chrono::Duration::minutes(minutes as i64);
        let end = end.format("%H:%M").to_string();
        let phone = cfg!(target_os = "android") || !crate::focus::desktop();
        let apps = if names.is_empty() { "nessuna oltre a questa".to_string() } else { names.join(", ") };
        let text = format!(
            "{minutes} minuti, fino alle {end}.\n\nApp permesse: {apps}{}.\n\nAl pit stop: {}.\n\nIl blocco vale anche fuori pista e, dopo le {end}, finché non premi «Termina».{}{}",
            if phone { " (più telefono e sveglia)" } else { " (più file, impostazioni e terminale)" },
            if set.focus_pit_free {
                if phone {
                    "app libere, tranne Impostazioni e installer"
                } else {
                    "app libere"
                }
            } else {
                "app bloccate"
            },
            if !set.focus_dnd {
                ""
            } else if set.focus_pit_free {
                "\n\n«Non disturbare»: acceso, tranne al pit stop."
            } else {
                "\n\n«Non disturbare»: acceso."
            },
            if phone {
                ""
            } else {
                "\n\nLe altre app si chiudono 10 secondi dopo l'avviso: salva prima il lavoro."
            }
        );
        self.open_dialog(Dialog::FocusStart, "Sei sicuro?", &text, "Continua");
    }

    /// Seconda conferma: le conseguenze di una concentrazione interrotta a forza.
    pub(super) fn focus_confirm_again(&mut self) {
        let minutes = match self.focus_join_until {
            Some(u) => ((u / 1000 - Self::now_secs()).max(60) as u32).div_ceil(60),
            None => self.focus_minutes(),
        };
        let end = (chrono::Local::now() + chrono::Duration::minutes(minutes as i64)).format("%H:%M").to_string();
        self.open_dialog(
            Dialog::FocusStart2,
            "SEI SICURO?",
            &format!(
                "Dura fino alle {end}.\n\nSe la interrompi prima, in qualsiasi modo:\n• ×0,5 per 30 minuti, al posto di tutti gli altri moltiplicatori;\n• perdi fino a metà dei punti fatti nel blocco: meno, più sei vicino alla fine."
            ),
            "Blocca e studia",
        );
    }

    /// «Interrompi la concentrazione»: prima dice quanto costa, adesso.
    pub(super) fn focus_break_ask(&mut self) {
        let now = Self::now_secs();
        let Some(b) = self.study_log.focus.clone().filter(|b| now < b.until) else {
            self.toast("Nessun blocco di concentrazione da interrompere");
            return;
        };
        let (today, total) = self.focus_points(now);
        let lost = prep_core::group::break_penalty(&b, now, total).min(today.max(0.0));
        let left = ((b.until - now) as u32).div_ceil(60);
        // concentrazione condivisa con un altro proprio dispositivo: finisce anche là
        let shared = self.twin_focus_until(now).is_some() || self.twin_active(now);
        let both = if shared {
            "\n\nSi interrompe anche sull'altro tuo dispositivo; il malus conta una volta sola."
        } else {
            ""
        };
        self.open_dialog(
            Dialog::FocusBreak,
            "Interrompere la concentrazione?",
            &format!(
                "Mancano {left} minuti.\n\nSe la interrompi adesso:\n• punti di oggi da {} a {} (−{});\n• ×0,5 per 30 minuti, al posto di tutti gli altri moltiplicatori.\n\nLe app tornano libere subito.{both}",
                super::group::fmt_pts(today),
                super::group::fmt_pts((today - lost).max(0.0)),
                super::group::fmt_pts(lost)
            ),
            "Interrompi",
        );
    }

    /// Interruzione confermata: il malus prima (così `focus_watch` non lo conta due volte), poi
    /// il blocco nativo finisce.
    pub(super) fn focus_force_break(&mut self) {
        let now = Self::now_secs();
        if self.study_log.focus.as_ref().is_none_or(|b| now >= b.until) {
            return;
        }
        // i punti della sessione in corso nel registro, prima di toglierne una parte
        self.study_flush(now);
        let Some(b) = self.study_log.focus.as_mut() else { return };
        b.alive = now;
        let total = self.focus_points(now).1;
        let lost = self.study_log.focus_break(now, total, &chrono::Local);
        let _ = self.study_log.save(&self.store.base);
        crate::focus::stop();
        let ui = self.ui();
        ui.global::<AppState>().set_focus_dock_open(false);
        ui.global::<AppState>().set_sheet_open(false);
        self.focus_on = false;
        if self.joined_twin.take().is_some() {
            self.save_twin_state();
        }
        self.group_send();
        self.group_store_card(now);
        self.refresh_focus();
        self.refresh_group();
        self.toast(format!("Concentrazione interrotta: −{} punti, ×0,5 per 30 minuti", super::group::fmt_pts(lost)));
    }

    /// Conferma data: blocco e sessione di studio partono.
    pub(super) fn focus_begin(&mut self) {
        self.focus_confirm = None;
        let join = self.focus_join_until.take();
        let until = join.unwrap_or_else(|| Utc::now().timestamp_millis() + self.focus_minutes() as i64 * 60_000);
        let minutes = ((until - Utc::now().timestamp_millis()).max(60_000) / 60_000).max(1);
        let set = self.store.settings();
        crate::focus::start(&self.focus_json(until, &set.focus_allowed, set.focus_pit_free));
        let now = Self::now_secs();
        let total = self.focus_points(now).1;
        self.study_log.focus_begin(now, until / 1000, total);
        self.study_log.focus_stamp(APP_VERSION);
        let _ = self.study_log.save(&self.store.base);
        self.ui().global::<AppState>().set_focus_open(false);
        // sessione già aperta su un altro proprio dispositivo: la concentrazione si somma a quella
        if self.twin_active(now) && self.shown_state() == prep_core::group::State::Idle {
            // niente sessione locale da riprendere dopo una chiusura forzata (B4)
            let _ = vfs::remove_file(&self.session_path());
            if self.study_log.sess_close_orphan(now) {
                let _ = self.study_log.save(&self.store.base);
            }
            self.joined_twin = self.twin.as_ref().filter(|t| t.2 > 0).map(|t| (t.0.clone(), t.2));
            self.save_twin_state();
            self.focus_on = true;
            self.group_send();
            self.toast(format!("Concentrazione avviata: {minutes} minuti"));
            self.refresh_focus();
            return;
        }
        if self.joined_twin.take().is_some() {
            self.save_twin_state();
        }
        self.study_set(prep_core::group::State::Studying);
        self.toast(format!("Concentrazione avviata: {minutes} minuti"));
        self.refresh_focus();
    }
}
