//! «Quanto vuoi essere spinto»: livello, voci e riposi scelti nelle Impostazioni, la serie di
//! giorni e «Ancora 5» dopo un quiz. Le regole stanno in `prep_core::nudge`.

use super::*;
use prep_core::nudge::{Level, Nudge, Streak, DAY_UNITS, VOICES};
use prep_core::session::{Session, SessionKind};

/// Dopo tanto senza toccare l'app, a «Termina» si chiede se si è studiato tutto il tempo.
const AWAY_SECS: i64 = 2 * 3600;

/// Titolo del quiz che chiude il giro della sera.
pub(super) const EVENING: &str = "Giro della sera";

/// Giro della sera in corso: le carte, poi le domande, poi basta.
pub(super) struct Evening {
    until: Instant,
    quiz: Vec<String>,
    /// carte e domande già riviste
    done: usize,
}

/// Errori di fretta in un quiz da cui conviene fermarsi, non fare altre 5 domande.
const TIRED: usize = 3;

impl Ctrl {
    pub(super) fn nudge(&self) -> Nudge {
        self.store.settings().nudge
    }

    fn nd_edit(&mut self, f: impl FnOnce(&mut Nudge)) {
        let mut s = self.store.settings();
        f(&mut s.nudge);
        if let Err(e) = self.store.save_settings(&s) {
            self.toast(format!("Errore: {e}"));
        }
        self.refresh_nudge();
        self.refresh_all();
        self.write_reminder();
    }

    pub(super) fn refresh_nudge(&self) {
        let n = self.nudge();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_nd_level(n.level as i32);
        st.set_nd_on(model(VOICES.map(|v| n.on(v)).to_vec()));
        st.set_nd_rest(model((0..7).map(|d| n.rest.contains(&d)).collect()));
        st.set_nd_evening(ss(&n.evening));
        let (h, m) = prep_core::recall::hour(&n, self.usual_start());
        st.set_nd_at(ss(format!("{h:02}:{m:02}")));
        st.set_nd_at_own(!n.at.is_empty());
        st.set_nd_dates(!n.no_dates);
        st.set_nd_plan(self.store.settings().reminder_enabled);
        use prep_core::nudge::TOLL_CHOICES;
        st.set_nd_toll_apps(model(TOLL_CHOICES.map(|(t, _)| ss(t)).to_vec()));
        st.set_nd_toll_sel(model((0..TOLL_CHOICES.len()).map(|i| n.has_toll(i)).collect()));
        // servono gli stessi due permessi della concentrazione
        if st.get_on_android() {
            let j: serde_json::Value =
                crate::focus::state().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let ok = |k: &str| j[k].as_bool().unwrap_or(false);
            st.set_nd_toll_need(ss(match (ok("usage"), ok("overlay")) {
                (false, _) if ok("restricted") => "appinfo",
                (false, _) => "usage",
                (_, false) => "overlay",
                _ => "",
            }));
            let on = n.on(prep_core::nudge::Voice::Toll);
            crate::focus::toll(&serde_json::json!({ "on": on, "apps": n.toll_apps, "rest": n.rest }).to_string());
        }
    }

    /// Ora dell'avviso scelta a mano; vuota = la trova l'app.
    pub(super) fn nd_at_set(&mut self, t: &str) {
        let time = prep_core::reminder::parse_time(t).map(|(h, m)| format!("{h:02}:{m:02}"));
        if time.is_none() && !t.trim().is_empty() {
            self.toast("Orario non valido");
            return self.refresh_nudge();
        }
        self.nd_edit(|n| {
            n.at = time.unwrap_or_default();
            n.asked = true;
        });
    }

    pub(super) fn nd_dates_set(&mut self, on: bool) {
        self.nd_edit(|n| n.no_dates = !on);
    }

    /// La notifica fissa col piano di oggi (Android).
    pub(super) fn nd_plan_set(&mut self, on: bool) {
        let mut s = self.store.settings();
        s.reminder_enabled = on;
        let _ = self.store.save_settings(&s);
        self.refresh_nudge();
        self.write_reminder();
    }

    /// «Quando ti ricordo di studiare?», finito un quiz: una volta sola, e solo se l'app non ha
    /// ancora capito a che ora si studia.
    pub(super) fn show_ask(&self) {
        let n = self.nudge();
        let ask = !n.asked && n.on(prep_core::nudge::Voice::Notify) && n.level != Level::Calm;
        let ask = ask && !cfg!(target_arch = "wasm32") && self.usual_start().is_none();
        self.ui().global::<AppState>().set_nd_ask(ask);
    }

    pub(super) fn nd_ask_pick(&mut self, k: i32) {
        self.ui().global::<AppState>().set_nd_ask(false);
        match prep_core::recall::MEALS.get(k as usize) {
            Some((_, t)) => self.nd_at_set(t),
            None => self.nd_edit(|n| {
                n.asked = true;
                n.set(prep_core::nudge::Voice::Notify, false);
            }),
        }
    }

    pub(super) fn nd_set_level(&mut self, k: i32) {
        let level = match k {
            0 => Level::Calm,
            1 => Level::Normal,
            _ => Level::Hooked,
        };
        self.nd_edit(|n| n.set_level(level));
    }

    pub(super) fn nd_toggle(&mut self, i: i32, on: bool) {
        if let Some(v) = VOICES.get(i as usize) {
            self.nd_edit(|n| n.set(*v, on));
        }
    }

    pub(super) fn nd_toll_toggle(&mut self, i: i32) {
        let mut ok = true;
        self.nd_edit(|n| ok = n.toll_toggle(i.max(0) as usize));
        if !ok {
            self.toast("Al massimo tre app");
        }
    }

    /// Accende o spegne un giorno di riposo: al massimo due.
    pub(super) fn nd_rest_toggle(&mut self, i: i32) {
        let d = i.clamp(0, 6) as u8;
        self.nd_edit(|n| match n.rest.iter().position(|x| *x == d) {
            Some(k) => {
                n.rest.remove(k);
            }
            None => {
                // con due già scelti il nuovo prende il posto del primo
                if n.rest.len() >= 2 {
                    n.rest.remove(0);
                }
                n.rest.push(d);
            }
        });
    }

    pub(super) fn nd_evening_set(&mut self, t: &str) {
        let t = t.trim();
        let time = match prep_core::reminder::parse_time(t) {
            Some((h, m)) => format!("{h:02}:{m:02}"),
            None if t.is_empty() => String::new(),
            None => {
                self.toast("Orario non valido");
                self.refresh_nudge();
                return;
            }
        };
        self.nd_edit(|n| n.evening = time);
    }

    pub(super) fn hide_if_alone(&self, s: &mut prep_core::group::Status) {
        if !self.nudge().on(prep_core::nudge::Voice::Race) {
            s.unseen();
        }
    }

    pub(super) fn streak(&self, log: &prep_core::group::StudyLog, today: chrono::NaiveDate) -> Streak {
        let units = prep_core::nudge::units(&self.content, &self.history);
        let first = log.days.keys().filter_map(|d| d.parse().ok()).chain(units.keys().copied()).min().unwrap_or(today);
        prep_core::nudge::streak(&self.nudge(), &units, |d| log.day(d), first, today)
    }

    pub(super) fn show_streak(&self, s: &Streak) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_streak_days(s.days as i32);
        st.set_streak_today(s.today_done());
        st.set_streak_left(s.left() as i32);
        st.set_streak_need((if s.missed.is_some() { DAY_UNITS * 2 } else { DAY_UNITS }) as i32);
        st.set_streak_missed(s.missed.is_some());
        st.set_streak_repairs(s.repairs as i32);
        st.set_streak_record(s.record as i32);
        st.set_streak_week(model(s.week.iter().map(|m| *m as i32).collect()));
    }

    /// «Ancora 5» sotto i risultati: mai di notte, dopo una simulazione, in «Tranquillo» o quando
    /// si sta tirando a caso.
    pub(super) fn show_more(&self, s: &Session) {
        self.show_ask();
        if !self.results_from_log {
            crate::ask_notify();
        }
        let rushed = s
            .items
            .iter()
            .filter(|i| i.kind == "q" && i.correct == Some(false) && !i.dontknow)
            .filter_map(|i| self.content.question(&i.id).map(|q| (q, i.secs)))
            .filter(|(q, secs)| *secs > 0 && prep_core::pace::rushed(q, *secs as f64))
            .count();
        let fits = matches!(s.kind, SessionKind::Practice | SessionKind::Review | SessionKind::Drill)
            && !self.results_from_log
            && self.nudge().level != Level::Calm
            && rushed < TIRED
            && !prep_core::nudge::quiet(Local::now().time());
        let (text, goal) = fits.then(|| self.more_of()).flatten().unwrap_or_default();
        let (name, done, target) = goal.unwrap_or_default();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_r_more(ss(text));
        st.set_r_more_goal(ss(name));
        st.set_r_more_done(done as i32);
        st.set_r_more_target(target as i32);
    }

    /// «Studia ora» è diventato «Giro della sera».
    pub(super) fn evening_due(&self) -> bool {
        let n = self.nudge();
        let now = Local::now().naive_local();
        n.level != Level::Calm
            && n.is_evening(now.time())
            && n.evening_done != prep_core::nudge::evening_day(now).to_string()
    }

    pub(super) fn evening_start(&mut self) {
        let (cards, quiz) = prep_core::nudge::evening(&self.content, &self.history, Utc::now());
        let until = Instant::now() + Duration::from_secs(prep_core::nudge::EVENING_SECS);
        self.evening = Some(Evening { until, quiz, done: 0 });
        self.ui().global::<AppState>().set_theme_mode(2);
        if cards.is_empty() {
            return self.evening_quiz();
        }
        self.run_cards(cards, None);
        if let Some(r) = &mut self.cards {
            r.deadline = Some(until);
        }
        self.ui().global::<AppState>().set_c_evening(true);
    }

    /// Finite le carte (`n`): le domande, se c'è ancora tempo.
    pub(super) fn evening_cards_done(&mut self, n: usize) {
        if let Some(e) = &mut self.evening {
            e.done += n;
        }
        self.evening_quiz();
    }

    fn evening_quiz(&mut self) {
        let Some(e) = &mut self.evening else { return };
        let ids = std::mem::take(&mut e.quiz);
        if ids.is_empty() || Instant::now() >= e.until {
            return self.evening_end(0);
        }
        self.cards = None;
        self.start_quiz(SessionKind::Practice, ids, EVENING.into(), None, None);
    }

    /// Il tempo del giro è finito: si chiude alla domanda che si sta guardando.
    pub(super) fn evening_over(&self, title: &str) -> bool {
        title == EVENING && self.evening.as_ref().is_some_and(|e| Instant::now() >= e.until)
    }

    /// Lasciato a metà: torna tutto come prima.
    pub(super) fn evening_drop(&mut self) {
        if self.evening.take().is_some() {
            self.evening_theme();
        }
    }

    fn evening_theme(&self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_c_evening(false);
        st.set_theme_mode(self.store.settings().theme_mode as i32);
    }

    /// Fatto: quante cose, quante domani, e «Buonanotte».
    pub(super) fn evening_end(&mut self, n: usize) {
        let Some(e) = &mut self.evening else { return };
        e.done += n;
        let done = e.done;
        let day = prep_core::nudge::evening_day(Local::now().naive_local());
        self.nd_edit(|n| n.evening_done = day.to_string());
        let tomorrow = Utc::now() + chrono::Duration::hours(24);
        let due = select::count_due(&self.content, &self.history, &Scope::All, tomorrow).0;
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let one = |n: usize| if n == 1 { "cosa" } else { "cose" };
        st.set_c_summary(ss(match (done, due) {
            (0, _) => "Per oggi basta così.".to_string(),
            (_, 0) => format!("Hai rivisto {done} {}.", one(done)),
            _ => format!(
                "Hai rivisto {done} {}.\nDomani te ne chiedo {}.",
                one(done),
                due.min(prep_core::nudge::EVENING_MAX)
            ),
        }));
        st.set_c_done(true);
        st.set_c_evening(true);
        self.set_page(P_CARDS);
    }

    /// Si sta usando l'app: se in pista non succedeva da ore, «Termina» farà una domanda.
    pub(super) fn touched(&mut self) {
        let now = Self::now_secs();
        if self.session_start > 0 && self.touch.0 > 0 && now - self.touch.0 >= AWAY_SECS {
            self.touch.1 = true;
        }
        self.touch.0 = now;
    }

    /// «Hai studiato tutto il tempo?», per la sessione appena chiusa.
    pub(super) fn ask_worked(&mut self, start: i64) {
        let Some(secs) = self.study_log.last_secs(start) else { return };
        let mins = (secs / 60) as i32;
        self.open_dialog(Dialog::Worked(start), "Hai studiato tutto il tempo?", "Se no, correggi qui.", "Conferma");
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_dialog_mins(mins);
        st.set_dialog_mins_max(mins);
    }

    pub(super) fn worked_ok(&mut self, start: i64) {
        let keep = {
            let ui = self.ui();
            let st = ui.global::<AppState>();
            // tutto: anche i secondi oltre il minuto
            if st.get_dialog_mins() >= st.get_dialog_mins_max() {
                return;
            }
            st.get_dialog_mins().max(0) as u64 * 60
        };
        if self.study_log.trim_last(start, keep, &Local) > 0 {
            let _ = self.study_log.save(&self.store.base);
            // il mezzo torna dov'è giusto, e gli altri lo sanno subito
            let me = self.user_id();
            self.car_track.remove(&me);
            self.group_send();
            self.group_store_card(Self::now_secs());
            self.refresh_group();
            self.refresh_today_time();
            self.write_reminder();
        }
    }

    pub(super) fn results_more(&mut self) {
        self.results_leave();
        self.play_next();
    }
}
