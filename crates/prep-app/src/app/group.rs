//! Studio di gruppo: gara, classifica, amministrazione, foto e avvisi.

use super::locker::abiti_v;
use super::*;

/// Dimensione massima (JSON) di un messaggio di schede: sta comodo in un evento dei relay.
const CARDS_BYTES: usize = 20_000;

impl Ctrl {
    // ---------- studio di gruppo ----------

    /// Colore della propria monoposto: scelto nel Profilo, altrimenti l'accento di sistema,
    /// altrimenti uno fisso ricavato dall'identificativo.
    pub(super) fn my_color(&mut self) -> u32 {
        let c = self.store.settings().car_color;
        if c != 0 {
            return c;
        }
        self.auto_color()
    }

    pub(super) fn auto_color(&mut self) -> u32 {
        if let Some(a) = self.accent {
            return a;
        }
        let id = self.device_id();
        let h = p2p::sha256_hex(id.as_bytes());
        let n = usize::from_str_radix(&h[..4], 16).unwrap_or(0);
        prep_core::group::CAR_COLORS[n % prep_core::group::CAR_COLORS.len()]
    }

    /// Colori del tema: quello scelto in Aspetto, altrimenti quelli di sistema, altrimenti il blu
    /// predefinito; aggiorna anche le proposte della sezione Aspetto e il colore automatico della
    /// monoposto.
    pub(super) fn apply_theme(&mut self) {
        let chosen = self.store.settings().theme_color;
        let tones = match (&self.system_tones, chosen) {
            (Some(t), 0) => t.clone(),
            (_, 0) => crate::palette::tones_from_seed(crate::palette::DEFAULT_SEED),
            (_, c) => crate::palette::tones_from_seed(c),
        };
        // computer: l'icona dell'app nel colore scelto
        #[cfg(all(target_os = "linux", not(target_arch = "wasm32")))]
        if let Some(c) = crate::palette::icon_colors(&tones) {
            crate::appicon::install(self.store.base.clone(), c);
        }
        if let Some((light, dark)) = crate::palette::dyn_roles(&tones) {
            self.accent = Some(light[0]);
            let ui = self.ui();
            let m3 = ui.global::<crate::M3>();
            let to = |v: &[u32]| model(v.iter().map(|x| slint::Color::from_argb_encoded(*x)).collect::<Vec<_>>());
            m3.set_dyn_light(to(&light));
            m3.set_dyn_dark(to(&dark));
            m3.set_dynamic(true);
            #[cfg(target_os = "linux")]
            if let Some(p) = &self.focus_pill {
                use slint::ComponentHandle;
                let pm = p.global::<crate::M3>();
                pm.set_dyn_light(to(&light));
                pm.set_dyn_dark(to(&dark));
                pm.set_dynamic(true);
            }
        }
        // proposte: «sistema» (se c'è) e i colori fissi
        let mut v = Vec::new();
        if let Some(t) = &self.system_tones {
            let sys = crate::palette::dyn_roles(t).map(|(l, _)| l[0]).unwrap_or(crate::palette::DEFAULT_SEED);
            v.push(SwatchVM { color: slint::Color::from_argb_encoded(sys), value: 0, sel: chosen == 0, auto: true });
        }
        for (i, s) in crate::palette::SEEDS.iter().enumerate() {
            let sel = chosen == *s || (chosen == 0 && self.system_tones.is_none() && i == 0);
            v.push(SwatchVM { color: slint::Color::from_argb_encoded(*s), value: *s as i32, sel, auto: false });
        }
        self.ui().global::<AppState>().set_theme_swatches(model(v));
        self.refresh_car_colors();
    }

    pub(super) fn set_theme_color(&mut self, c: u32) {
        let mut s = self.store.settings();
        // il blu predefinito senza colori di sistema equivale a «automatico»
        s.theme_color = if self.system_tones.is_none() && c == crate::palette::DEFAULT_SEED { 0 } else { c };
        let _ = self.store.save_settings(&s);
        self.apply_theme();
        self.group_send();
        self.refresh_group();
    }

    /// Chiaro, scuro o come il sistema (0 sistema, 1 chiaro, 2 scuro).
    pub(super) fn set_theme_mode(&mut self, mode: i32) {
        let mut s = self.store.settings();
        s.theme_mode = mode.clamp(0, 2) as u8;
        let _ = self.store.save_settings(&s);
        self.ui().global::<AppState>().set_theme_mode(s.theme_mode as i32);
    }

    /// Simulazioni: correzione a ogni domanda (come nei quiz) o alla consegna.
    pub(super) fn set_sim_instant(&mut self, on: bool) {
        let mut s = self.store.settings();
        s.sim_instant = on;
        let _ = self.store.save_settings(&s);
        self.ui().global::<AppState>().set_sim_instant(on);
    }

    /// Impostazioni › Studio › Allenamento: «Pausa dopo un errore».
    pub(super) fn set_pause_after_wrong(&mut self, on: bool) {
        let mut s = self.store.settings();
        s.pause_after_wrong = on;
        let _ = self.store.save_settings(&s);
        self.ui().global::<AppState>().set_pause_after_wrong(on);
    }

    /// Animazioni ridotte: la scelta in Aspetto, oppure (di base) quella di Android.
    pub(super) fn set_reduce_motion(&mut self, on: bool) {
        let mut s = self.store.settings();
        s.reduce_motion = if on == crate::system_reduce_motion() {
            0
        } else if on {
            1
        } else {
            2
        };
        let _ = self.store.save_settings(&s);
        self.apply_reduce_motion();
    }

    pub(super) fn apply_reduce_motion(&self) {
        let on = match self.store.settings().reduce_motion {
            1 => true,
            2 => false,
            _ => crate::system_reduce_motion(),
        };
        let ui = self.ui();
        ui.global::<crate::Motion>().set_reduce(on);
        ui.global::<AppState>().set_reduce_motion(on);
    }

    pub(super) fn set_car_color(&mut self, c: u32) {
        let mut s = self.store.settings();
        s.car_color = c;
        let _ = self.store.save_settings(&s);
        self.refresh_car_colors();
        self.group_send();
        self.refresh_group();
    }

    pub(super) fn refresh_car_colors(&mut self) {
        let current = self.store.settings().car_color;
        let auto = self.auto_color();
        let mut v =
            vec![SwatchVM { color: slint::Color::from_argb_encoded(auto), value: 0, sel: current == 0, auto: true }];
        v.extend(prep_core::group::CAR_COLORS.iter().map(|c| SwatchVM {
            color: slint::Color::from_argb_encoded(*c),
            value: *c as i32,
            sel: current == *c,
            auto: false,
        }));
        self.ui().global::<AppState>().set_car_swatches(model(v));
        self.px_refresh_skins();
    }

    /// Stato da mandare al gruppo; con `hist` anche la mappa di calore (si manda ogni tanto).
    pub(super) fn my_group_status(&mut self, now: i64, hist: bool) -> prep_core::group::Status {
        self.study_settle(now);
        let color = self.my_color();
        let name = self.display_name();
        let mut s = prep_core::group::my_status(
            &name,
            color,
            self.shown_state(),
            // solo lo studio di questo dispositivo: il gruppo somma quelli di ogni dispositivo
            &self.study_log,
            // da solo (quiz a letto) agli altri arrivano solo i punti già nel registro
            self.study_since.filter(|_| !self.study_auto),
            &prep_core::group::Clock::local(now),
            hist,
            self.score_now(now),
        );
        s.pit_since = self.pit_since.unwrap_or(0);
        let set = self.store.settings();
        s.skin = set.car_skin;
        s.abiti = set.car_abiti;
        // l'istante al millesimo (se è ancora lo stesso secondo): gli altri stimano meglio lo
        // scarto degli orologi
        let ms = Utc::now().timestamp_millis();
        s.at_ms = if ms.div_euclid(1000) == now { ms } else { 0 };
        s.doing = self.doing();
        s.uid = self.user_id();
        s.dev = self.device_id();
        s.since = if self.shown_state() == prep_core::group::State::Idle { 0 } else { self.session_start };
        s.focus = self.focus_on;
        // malus visibili agli altri: paracadute (×0,5) e cortocircuito (bandiera gialla)
        let debuff = self.study_log.others.values().map(|o| o.debuff_until).fold(self.study_log.debuff_until, i64::max);
        s.chute_until = if debuff > now { debuff } else { 0 };
        s.short_until = self.study_log.focus.as_ref().filter(|b| b.yellow(now)).map(|b| b.until).unwrap_or(0);
        let set = self.store.settings();
        s.photo = set.photo;
        s.prev = set.prev_ids;
        if hist {
            s.prof = Some(self.my_prof());
            s.sday = self.sday_stato();
        }
        s
    }

    /// Numeri del proprio profilo sull'esame attivo: quiz, simulazioni, flashcard, obiettivi.
    pub(super) fn my_prof(&self) -> prep_core::group::Prof {
        use prep_core::session::SessionKind;
        let today = Local::now().date_naive();
        // materia nascosta ai compagni: il nome dell'esame non parte
        let shown =
            self.agenda.by_pack(&self.exams.active).and_then(|id| self.agenda.exams.get(id)).is_none_or(|e| e.show);
        let name = self.exams.get(&self.exams.active).map(|e| e.name.clone()).filter(|_| shown);
        let mut p = prep_core::group::Prof { exam: name.unwrap_or_default(), ..Default::default() };
        p.week = prep_core::together::week_key(today);
        for s in &self.sessions {
            let on = s.started_at.with_timezone(&Local).date_naive();
            let (on_today, on_week) = (on == today, prep_core::together::week_key(on) == p.week);
            match s.kind {
                SessionKind::Practice | SessionKind::Exam | SessionKind::Review => {
                    let n = s.items.iter().filter(|i| i.given.is_some()).count() as u32;
                    let ok = s.items.iter().filter(|i| i.correct == Some(true)).count() as u32;
                    p.q_all += n;
                    p.q_all_ok += ok;
                    p.reps_week += if on_week { n } else { 0 };
                    if on_today {
                        p.q_today += n;
                        p.q_today_ok += ok;
                    }
                    if s.kind == SessionKind::Exam {
                        p.sims += 1;
                    }
                }
                // i termini da fissare sono carte anche loro
                SessionKind::Flashcards | SessionKind::Terms => {
                    let n = s.items.iter().filter(|i| i.grade.is_some()).count() as u32;
                    p.cards_all += n;
                    p.reps_week += if on_week { n } else { 0 };
                    if on_today {
                        p.cards_today += n;
                    }
                }
                // le ripetizioni rifanno domande appena viste: non contano nei numeri del profilo
                SessionKind::Flags | SessionKind::Drill => {}
            }
        }
        if let Some(g) = self.today_goals() {
            let done = prep_core::plan::done_on(&self.content, &self.history, today);
            p.goals_total = g.topics.len() as u32;
            p.goals_done =
                g.topics.iter().zip(&g.targets).filter(|(t, n)| done.get(*t).copied().unwrap_or(0) >= **n).count()
                    as u32;
        }
        p
    }

    /// Identificativo dell'utente nei gruppi (uguale su tutti i propri dispositivi che usano
    /// lo stesso nome utente e la stessa password di sincronizzazione).
    pub(super) fn user_id(&mut self) -> String {
        let now = Self::now_secs();
        if let Some((id, at)) = &self.uid_cache {
            if now - at < 5 {
                return id.clone();
            }
        }
        let s = self.store.settings();
        let dev = self.device_id();
        let derived = if let Some(seed) = p2p::Room::decode_seed(&s.p2p_room_key) {
            p2p::Room::user_id_from_seed(&seed)
        } else if !s.p2p_password.is_empty() {
            prep_core::group::user_id(&s.username, &s.p2p_password, &dev)
        } else {
            dev
        };
        let id = self.adopt_user_id(derived);
        self.uid_cache = Some((id.clone(), now));
        id
    }

    /// Fissa l'id utente la prima volta; poi cambia solo da «dispositivo» a «ricavato da nome
    /// utente e password della sincronizzazione» (così telefono e web app diventano la stessa
    /// persona), ricordando il vecchio id e aggiornandolo nei gruppi salvati.
    pub(super) fn adopt_user_id(&mut self, derived: String) -> String {
        let mut s = self.store.settings();
        let dev = self.device_id();
        if s.user_id.is_empty() {
            s.user_id = derived;
            // installazione nuova: un id già usato dagli altri propri dispositivi avrà la meglio
            s.user_id_since = Self::now_secs();
            let _ = self.store.save_settings(&s);
        } else if s.user_id == dev && derived != dev {
            s.prev_ids.push(dev.clone());
            s.user_id = derived.clone();
            s.user_id_since = Self::now_secs();
            let _ = self.store.save_settings(&s);
            self.groups.rename_user(&dev, &derived);
            let now = Self::now_secs();
            for g in &mut self.groups.groups {
                if g.admin == derived && !g.admin_sk.is_empty() {
                    g.info_at = now.max(g.info_at + 1);
                    g.sign_current_info();
                }
            }
            let _ = self.groups.save(&self.store.base);
            self.uid_cache = None;
            // gli altri lo sanno dal prossimo stato e dalle nuove impostazioni firmate; la
            // scheda sui relay si sostituisce subito (con l'id vecchio in `prev`)
            self.group_send();
            self.group_send_info();
            self.card_stored.0 = 0;
            self.group_store_card(now);
        }
        s.user_id
    }

    /// Cosa si sta studiando, da quello che è aperto nell'app (resta l'ultima attività
    /// riconosciuta anche quando si passa ad altre schermate).
    pub(super) fn doing(&mut self) -> String {
        let page = self.ui().global::<AppState>().get_page();
        let now = match page {
            3 => self.quiz.as_ref().map(|q| {
                let what = match q.kind {
                    SessionKind::Exam => "Simulazione d'esame",
                    SessionKind::Drill => "Ripetizione",
                    _ => "Quiz",
                };
                format!("{what} · {}", q.title)
            }),
            5 => Some("Flashcard".to_string()),
            9 => self.reader.as_ref().map(|r| format!("Lettura · {}", r.title)),
            12 => self.tool_title(),
            _ => None,
        };
        if let Some(d) = now {
            self.last_doing = self.active_label(d);
        }
        if self.last_doing.is_empty() {
            // nessuna attività nell'app da quando si studia (libro di carta, appunti…): la materia
            self.last_exam = self.subject();
            return self.subject_label(&self.last_exam);
        }
        self.last_doing.clone()
    }

    /// Porta nel registro il tratto di studio in corso (alla pausa, alla fine, ogni tanto).
    pub(super) fn study_flush(&mut self, now: i64) {
        if let Some(t) = self.study_since {
            // diviso alle mezzanotti: un tratto dalle 23 all'una conta un'ora per giorno
            // (partito da solo: mai il tempo in cui il dispositivo dormiva)
            let end = if self.study_auto { self.auto.safe(now).max(t.min(now)) } else { now };
            let end = end.min(t.saturating_add(6 * 3600));
            let start = t.min(end);
            if end > start {
                let what = self.doing();
                // il moltiplicatore con cui il tratto è stato mostrato (e mandato agli altri)
                let (mult, plain) = self.study_seg.unwrap_or_else(|| self.seg_mults(now));
                // con la parte dovuta al bonus della concentrazione (per la bandiera gialla)
                // ogni giorno col suo bonus: lo study day comincia e finisce a mezzanotte
                let parti = prep_core::studyday::by_day(start, end, &Local);
                let primo = parti.first().map(|p| p.2);
                let oggi = Local::now().date_naive();
                for (a, b, d) in parti {
                    // cominciato ieri con un bonus che oggi non c'è: la parte di oggi vale come adesso
                    let scaduto = d == oggi
                        && primo.is_some_and(|p| p < oggi && self.sday_boost(p, 0) != self.sday_boost(oggi, 0));
                    let (mult, plain) = self.seg_del_giorno(d, now).unwrap_or_else(|| {
                        if scaduto {
                            self.seg_mults(now)
                        } else {
                            (mult, plain)
                        }
                    });
                    let bonus = (mult - plain).max(0.0) * (b - a) as f64;
                    self.study_log.add_exam_seg(a, b, &what, &self.last_exam, mult, bonus, &Local);
                }
                let _ = self.study_log.save(&self.store.base);
            }
            let studying = self.study_state == prep_core::group::State::Studying;
            self.study_since = if studying { Some(now) } else { None };
            self.study_seg = if studying { Some(self.seg_mults(now)) } else { None };
            // l'inizio del tratto ancora aperto: se l'app viene chiusa e la concentrazione la
            // riapre, si riparte da qui (non dall'inizio, già nel registro)
            if studying && end > start {
                self.save_study_session(now);
            }
        }
    }

    /// Il moltiplicatore di un tratto finito in un altro giorno (telefono addormentato a cavallo
    /// della mezzanotte), se quel giorno ha un bonus diverso da oggi.
    fn seg_del_giorno(&self, d: NaiveDate, now: i64) -> Option<(f64, f64)> {
        let oggi = Local::now().date_naive();
        let (suo, di_oggi) = (self.sday_boost(d, 0), self.sday_boost(oggi, 0));
        (d != oggi && suo != di_oggi).then(|| {
            let yellow = self.study_log.focus.as_ref().is_some_and(|b| b.yellow(now));
            let focus = if yellow { 0 } else { u32::from(self.focus_on) + self.twin_focus(now) };
            (self.score_on(now, focus, suo).mult, self.score_on(now, 0, suo).mult)
        })
    }

    /// Moltiplicatore adesso, con e senza il bonus della concentrazione.
    fn seg_mults(&self, now: i64) -> (f64, f64) {
        (self.score_now(now).mult, self.score_with(now, 0).mult)
    }

    /// Tratto di studio a moltiplicatore costante: se il moltiplicatore è cambiato (scia di un
    /// compagno, concentrazione, piano, gomme…) il tratto fatto fin qui si chiude con quello di
    /// prima. Senza, i secondi già fatti verrebbero ricontati con il nuovo valore e i punti
    /// salterebbero avanti o indietro, qui e sulla pista degli altri.
    pub(super) fn study_settle(&mut self, now: i64) {
        if self.study_since.is_none() {
            self.study_seg = None;
            return;
        }
        let cur = self.seg_mults(now);
        match self.study_seg {
            None => self.study_seg = Some(cur),
            Some(seg) if (seg.0 - cur.0).abs() > 1e-9 || (seg.1 - cur.1).abs() > 1e-9 => {
                self.study_flush(now);
                if self.study_since.is_some() {
                    self.study_seg = Some(cur);
                }
            }
            Some(_) => {}
        }
    }

    pub(super) fn group_send(&mut self) {
        let in_group = self.group.as_ref().is_some_and(|p| p.started);
        let synced = self.p2p.as_ref().is_some_and(|p| p.started);
        if !in_group && !synced {
            return;
        }
        let now = Self::now_secs();
        self.group_last_send = now;
        // ai propri altri dispositivi basta lo stato (una sola sessione di studio alla volta)
        if synced {
            let mut light = self.my_group_status(now, false);
            light.hist = None;
            light.prof = None;
            // solo ai propri dispositivi: quando finisce la concentrazione qui
            light.focus_until = if self.focus_on { self.local_focus_until() } else { 0 };
            // «Termina» chiesto all'altro proprio dispositivo (finché non risulta chiusa)
            light.stop = self.twin_stop.as_ref().map(|t| t.1).unwrap_or(0);
            // e le sessioni finite nelle ultime ore (il tempo in comune si sistema appena ci si ritrova)
            light.spans = self.study_log.own().sessions.into_iter().filter(|(_, b)| now - b < 12 * 3600).collect();
            self.with_engine(Sess::Sync, move |e, _| vec![e.group_status(light)]);
        }
        if !in_group {
            return;
        }
        self.group_rekey_due(now);
        // la mappa di calore viaggia al più una volta al minuto
        let hist = now - self.hist_sent >= 60;
        if hist {
            self.hist_sent = now;
        }
        let mut status = self.my_group_status(now, hist);
        self.hide_if_alone(&mut status);
        if let Some(g) = self.groups.active_mut() {
            // la propria chiave personale: per riceverne la chiave quando l'amministratore chiude
            // il gruppo, e per riconoscere la scelta firmata dello study day
            let fresh_key = g.my_sk.is_empty();
            status.gpk = g.my_pk();
            if fresh_key {
                let _ = self.groups.save(&self.store.base);
            }
        }
        self.with_engine(Sess::Group, move |e, _| vec![e.group_status(status)]);
        self.group_request_key(now);
    }

    /// Gruppo attivo su approvazione (si entra solo se l'amministratore accetta).
    pub(super) fn group_closed(&self) -> bool {
        self.groups.active().is_some_and(|g| g.closed())
    }

    /// Gruppo su approvazione: tutto ciò che va nella stanza tranne presentazioni, impostazioni,
    /// richieste e chiavi viaggia sigillato con la chiave del gruppo; senza chiave (in attesa)
    /// non parte niente. Nessun collegamento diretto, e la presentazione non porta il nome.
    pub(super) fn group_seal_outs(&mut self, outs: Vec<p2p::Out>) -> Vec<p2p::Out> {
        use prep_core::group::{GroupMsg, Inner};
        let Some(g) = self.groups.active() else { return outs };
        if !g.closed() {
            return outs;
        }
        let member = !g.needs_key() || !g.key.is_empty();
        let mut v = Vec::with_capacity(outs.len());
        for mut o in outs {
            let inner = match &mut o.msg {
                p2p::Msg::Hello { name, platform, .. } => {
                    name.clear();
                    platform.clear();
                    v.push(o);
                    continue;
                }
                p2p::Msg::GroupMsg(GroupMsg::Info { .. } | GroupMsg::JoinReq { .. } | GroupMsg::Keys { .. }) => {
                    v.push(o);
                    continue;
                }
                p2p::Msg::GroupMsg(GroupMsg::Sealed { .. }) => {
                    v.push(o);
                    continue;
                }
                p2p::Msg::Group(status) => Inner::Status { status: status.clone() },
                p2p::Msg::GroupMsg(m) => Inner::Msg { msg: m.clone() },
                p2p::Msg::GroupPhoto { hash } => {
                    use base64::Engine as _;
                    let data = base64::engine::general_purpose::STANDARD.encode(&o.payload);
                    Inner::Msg { msg: GroupMsg::Photo { hash: hash.clone(), data } }
                }
                _ => continue,
            };
            if !member {
                continue;
            }
            if let Some(sealed) = g.seal(&inner) {
                o.msg = p2p::Msg::GroupMsg(sealed);
                o.payload = Vec::new();
                v.push(o);
            }
        }
        v
    }

    /// Qualcuno è arrivato nella stanza di un gruppo su approvazione: gli si ripetono le
    /// impostazioni (in chiaro, servono anche a chi chiede di entrare) e, se si è membri, il
    /// proprio stato e le schede (sigillati).
    pub(super) fn group_joined_closed(&mut self) {
        self.hist_sent = 0;
        self.group_send_info_as(true);
        self.group_send();
        self.group_send_cards();
    }

    /// Senza la chiave del gruppo (in attesa di essere accettati, o cambiata mentre si era via):
    /// si chiede di entrare, una volta al minuto (la prima conservata sui relay per
    /// l'amministratore offline).
    pub(super) fn group_request_key(&mut self, now: i64) {
        let me = self.user_id();
        let name = self.display_name();
        let photo = self.store.settings().photo;
        let Some(g) = self.groups.active_mut() else { return };
        if !g.wants_join() {
            return;
        }
        if now - self.join_req_sent < 60 {
            return;
        }
        let first = self.join_req_sent == 0;
        self.join_req_sent = now;
        let fresh = g.my_sk.is_empty();
        let Some(req) = g.join_req(&me, &name, &photo, now) else { return };
        if fresh {
            let _ = self.groups.save(&self.store.base);
        }
        self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(req, first)]);
    }

    /// Amministratore: chiave da cambiare (quella che si ha è arrivata, da un altro proprio
    /// dispositivo, anche a chi qui risulta tolto): la si cambia appena si è nella stanza.
    fn group_rekey_due(&mut self, now: i64) {
        let me = self.user_id();
        let Some(g) = self.groups.active_mut() else { return };
        if !g.rekey_ready(now) {
            return;
        }
        let keys = g.rekey(&me, &[], now);
        let _ = self.groups.save(&self.store.base);
        self.group_send_info();
        self.group_send_info_stored();
        if let Some(k) = keys {
            self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(k, true)]);
        }
        self.refresh_group();
    }

    /// Amministratore: accetta o rifiuta la richiesta della chiave `pk`.
    pub(super) fn group_request_decide(&mut self, pk: &str, accept: bool) {
        let now = Self::now_secs();
        let Some(g) = self.groups.active_mut() else { return };
        let name = g.requests.iter().find(|r| r.pk == pk).map(|r| r.name.clone()).unwrap_or_default();
        let msg = if accept {
            g.accept(pk, now)
        } else {
            g.refuse(pk);
            None
        };
        let _ = self.groups.save(&self.store.base);
        if let Some(m) = msg {
            // impostazioni prima (chi entra deve sapere che il gruppo è su approvazione), poi la chiave
            self.group_send_info_stored();
            self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(m, true)]);
            self.toast(format!("«{name}» è entrato nel gruppo"));
        } else if !accept {
            self.toast(format!("Richiesta di «{name}» rifiutata"));
        }
        self.refresh_group();
    }

    /// Amministratore: rende su approvazione un gruppo nato aperto. Chi ha già mandato la
    /// propria chiave (versioni nuove) riceve la chiave del gruppo; gli altri dovranno chiedere.
    pub(super) fn group_close(&mut self) {
        if !self.is_group_admin() {
            return;
        }
        let me = self.user_id();
        let now = Self::now_secs();
        let Some(g) = self.groups.active_mut() else { return };
        if g.closed() {
            return;
        }
        let keys = g.rekey(&me, &[], now);
        let n = g.member_pks.len().saturating_sub(1);
        let _ = self.groups.save(&self.store.base);
        self.group_send_info();
        self.group_send_info_stored();
        if let Some(k) = keys {
            self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(k, true)]);
        }
        self.toast(if n > 0 {
            format!("Ora si entra su approvazione; {n} membri hanno già la chiave")
        } else {
            "Ora si entra su approvazione".to_string()
        });
        self.refresh_group();
    }

    pub(super) fn group_status_in(&mut self, sess: Sess, from: String, status: prep_core::group::Status, stored: bool) {
        if !matches!(sess, Sess::Group | Sess::Sync) {
            return;
        }
        let now = Self::now_secs();
        let mut fresh = false;
        let mut new = false;
        if !status.photo.is_empty() && crate::photo::valid_hash(&status.photo) {
            if self.photo_src.len() >= 256 && !self.photo_src.contains_key(&status.photo) {
                self.photo_src.clear();
            }
            self.photo_src.insert(status.photo.clone(), from.clone());
        }
        // stato di un altro proprio dispositivo: SOLO dalla stanza autenticata Sess::Sync
        // (mai fidarsi di un `uid` auto-dichiarato arrivato da altri membri su Sess::Group)
        if sess == Sess::Sync {
            if !status.uid.is_empty() && status.uid == self.user_id() && from != self.device_id() {
                let now_ms = Utc::now().timestamp_millis();
                if self.own_skew.len() >= 32 && !self.own_skew.contains_key(&from) {
                    self.own_skew.clear();
                }
                if self.pending_overlap.len() >= 32 && !self.pending_overlap.contains_key(&from) {
                    self.pending_overlap.clear();
                }
                // stima dello scarto orologio (nostro − suo) solo dai messaggi davvero live
                // (dopo `EOSE` del relay, o da WebRTC/BT) di `Sess::Sync`
                let live = !stored && self.sync_live;
                let skew = if live && status.at > 0 {
                    let sender_ms =
                        if status.at_ms.div_euclid(1000) == status.at { status.at_ms } else { status.at * 1000 };
                    self.own_skew.entry(from.clone()).or_default().update(now_ms, sender_ms)
                } else {
                    self.own_skew.get(&from).map(|s| s.secs()).unwrap_or(0)
                };
                // il «gemello» è il dispositivo con la sessione: un terzo dispositivo fermo non lo
                // sostituisce finché quello si fa sentire
                let keep = self
                    .twin
                    .as_ref()
                    .is_some_and(|(d, st, _, at)| *d != from && *st != prep_core::group::State::Idle && now - at < 35);
                if status.state != prep_core::group::State::Idle || !keep {
                    // `status.since` resta grezzo (nel suo orologio) per il token di `twin_stop`
                    self.twin = Some((from.clone(), status.state, status.since, now));
                }
                if self.own_devs.len() >= 32 && !self.own_devs.contains_key(&from) {
                    self.own_devs.clear();
                }
                // ricomparso (rete tornata, app riaperta): gli si manda subito il nostro stato,
                // così sistema il tempo studiato insieme prima che gli altri vedano la somma
                let back = self.own_devs.get(&from).is_none_or(|(_, t)| now - t > 20);
                // stato convertito al nostro orologio (MAI shiftare `status.stop`)
                let local_status = prep_core::group::shift_status(&status, skew);
                self.own_devs.insert(from.clone(), (local_status.clone(), now));
                let has_fresh_skew = self.own_skew.get(&from).is_some_and(|s| s.fresh(now, 60));
                if live || has_fresh_skew {
                    // la sua sessione è aperta: il tempo in comune con una nostra iniziata dopo
                    // (anche già finita) conta una volta sola
                    let mut spans = local_status.spans.clone();
                    if let Some((pending, _)) = self.pending_overlap.remove(&from) {
                        for (a, b) in pending {
                            if a > 0 && b > a {
                                spans.push((a.saturating_add(skew), b.saturating_add(skew)));
                            }
                        }
                    }
                    if local_status.state != prep_core::group::State::Idle && local_status.since > 0 {
                        spans.push((local_status.since, now));
                    }
                    if !spans.is_empty() {
                        self.own_overlap(&from, &spans, now);
                    }
                } else if !status.spans.is_empty() {
                    // evento pre-EOSE o stored senza ancora uno skew live fresco: rimanda 5 s
                    let entry = self.pending_overlap.entry(from.clone()).or_insert_with(|| (Vec::new(), now + 5));
                    entry.0.extend(status.spans.iter().copied());
                    entry.1 = entry.1.min(now + 5);
                }
                // la sessione a cui si era chiesto «Termina» (o ci si era uniti) non c'è più
                let mut twin_changed = false;
                if self.twin_stop.as_ref().is_some_and(|(d, s)| *d == from && status.since != *s) {
                    self.twin_stop = None;
                    twin_changed = true;
                }
                if self.joined_twin.as_ref().is_some_and(|(d, s)| *d == from && status.since != *s) {
                    self.joined_twin = None;
                    twin_changed = true;
                }
                if twin_changed {
                    self.save_twin_state();
                }
                // «Termina» premuto sull'altro proprio dispositivo, accodato a questa sessione
                // (anche arrivato mentre qui l'app era chiusa: la richiesta resta finché la vede)
                if status.stop != 0
                    && status.stop == self.session_start
                    && self.study_state != prep_core::group::State::Idle
                {
                    // là la concentrazione era arrivata alla fine: non è un «Termina» in anticipo
                    self.study_set_by(prep_core::group::State::Idle, !local_status.focus_finished(now));
                    self.toast("Sessione terminata dall'altro tuo dispositivo");
                }
                if live || has_fresh_skew {
                    self.twin_resolve(now);
                }
                self.focus_follow_twin(now);
                if back && now - self.group_last_send >= 1 {
                    self.group_send();
                }
            }
            return;
        }
        if let Some(g) = self.groups.active_mut() {
            let uid = if status.uid.is_empty() { from.clone() } else { status.uid.clone() };
            // dispositivo mai sentito (nuovo membro o riavvio): gli si ripetono subito le cose
            fresh = g.members.get(&uid).is_none_or(|m| !m.devices.contains_key(&from) || now - m.last_seen > 60);
            let new_member = !g.members.contains_key(&uid);
            g.note_member_key(&uid, &status.gpk);
            let (at, blocked) = (status.at, g.blocked(&uid, &from, &status.prev));
            g.status_in_ms(&from, status, Utc::now().timestamp_millis());
            new = new_member && g.members.contains_key(&uid);
            let took = g.members.get(&uid).and_then(|m| m.devices.get(&from)).is_some_and(|d| d.status.at == at);
            self.groups_dirty = true;
            if took {
                self.gdiag.ok(&from, now);
            } else {
                let why = if blocked {
                    "utente tra i rimossi"
                } else if at > now + 300 {
                    "orologio del mittente avanti"
                } else {
                    "stato non accettato (più vecchio o dispositivo di un altro utente)"
                };
                self.gdiag.drop(&from, why, now);
            }
        }
        self.maybe_warn_sync(now);
        if fresh {
            // l'amministratore manda le impostazioni del gruppo; tutti il proprio stato e le
            // schede di chi ora non c'è. A un membro mai sentito (appena entrato o riammesso)
            // subito quelle di tutti, anche di chi è uscito da poco e di chi si è appena
            // ripetuto per qualcun altro
            self.group_send_info_as(true);
            // le schede degli assenti le ripete uno solo: chi ha l'id minore tra i collegati;
            // gli altri aspettano qualche secondo e lasciano perdere se qualcuno l'ha già fatto
            if !self.cards_first(&from, now) {
                if self.cards_due == 0 {
                    // 4..8 s, a caso (chrono: funziona anche nella web app)
                    self.cards_due = now + 4 + i64::from(Utc::now().timestamp_subsec_millis() % 5);
                }
            } else if new {
                self.group_send_cards_to_new();
            } else {
                self.group_send_cards();
            }
            if now - self.group_last_send >= 3 {
                self.group_send();
            }
        }
        self.refresh_group();
    }

    /// Sessioni (inizio, fine) di un altro proprio dispositivo `dev`: dove una nostra sessione è
    /// iniziata dopo e si sovrappone (uno dei due era senza rete), il tempo in comune si toglie da
    /// qui. Serve anche quando l'altra è finita prima che ci si ritrovasse.
    pub(super) fn own_overlap(&mut self, dev: &str, spans: &[(i64, i64)], now: i64) {
        let me = self.device_id();
        let later = |a: i64, l: &prep_core::group::SessLedger| a < l.start || (a == l.start && dev < me.as_str());
        // solo se c'è davvero qualcosa da togliere (lo stato arriva ogni pochi secondi)
        let open = self.study_since;
        let any = spans.iter().any(|&(a, b)| {
            self.study_log.past.iter().chain(self.study_log.sess.iter()).any(|l| {
                later(a, l)
                    && (l.segs.iter().any(|g| g.start < b && g.end > a)
                        || (l.end == 0 && open.is_some_and(|t| t < b && now > a)))
            })
        });
        if !any {
            return;
        }
        // il tratto in corso entra prima nel registro (così si toglie anche la sua parte)
        self.study_flush(now);
        let mut secs = 0;
        for (a, b) in spans {
            secs += self.study_log.overlap_undo(dev, &me, *a, (*b).min(now), &Local);
        }
        if secs > 0 {
            let _ = self.study_log.save(&self.store.base);
            // il passaggio da un dispositivo all'altro (pochi secondi) non merita un avviso
            if secs >= 60 {
                self.toast(format!(
                    "Due dispositivi insieme: {} contati una volta sola",
                    prep_core::group::fmt_secs(secs)
                ));
            }
            // agli altri subito i numeri giusti
            self.group_send();
            self.refresh_group();
        }
    }

    /// Un altro proprio dispositivo ha una sessione di studio aperta (notizia recente e non già
    /// terminata da qui)?
    pub(super) fn twin_active(&self, now: i64) -> bool {
        self.twin.as_ref().is_some_and(|(d, st, since, at)| {
            *st != prep_core::group::State::Idle
                && now - at < 35
                && self.twin_stop.as_ref().is_none_or(|(sd, ss)| sd != d || *ss != *since)
        })
    }

    /// Se siamo accodati alla sessione di un altro proprio dispositivo (online o già uniti in
    /// concentrazione e ora offline), restituisce `(dev, raw_since)` da terminare.
    pub(super) fn twin_stoppable(&self, now: i64) -> Option<(String, i64)> {
        if self.shown_state() != prep_core::group::State::Idle {
            return None;
        }
        if self.twin_active(now) {
            return self.twin.as_ref().filter(|t| t.2 > 0).map(|t| (t.0.clone(), t.2));
        }
        if self.focus_on {
            if let Some((dev, since)) = self.joined_twin.as_ref() {
                if self.twin_stop.as_ref().is_none_or(|(sd, ss)| sd != dev || *ss != *since) {
                    return Some((dev.clone(), *since));
                }
            }
        }
        None
    }

    /// Richiede «Termina» sulla sessione dell'altro proprio dispositivo (persiste su disco finché
    /// non viene confermata al ritorno in rete) e libera il blocco nativo locale.
    pub(super) fn stop_twin(&mut self, dev: String, raw_since: i64) {
        let online = self.twin_active(Self::now_secs());
        self.twin_stop = Some((dev, raw_since));
        self.joined_twin = None;
        self.save_twin_state();
        if self.focus_on {
            self.focus_twin_session = 0;
            crate::focus::session(0);
        }
        self.group_send();
        self.refresh_group();
        self.refresh_focus();
        self.toast(if online {
            "Sessione terminata anche sull'altro tuo dispositivo"
        } else {
            "Sessione terminata qui: verrà chiusa sull'altro dispositivo appena torna in rete"
        });
    }

    /// Due propri dispositivi in sessione insieme: resta la sessione iniziata prima (a parità,
    /// quella del dispositivo con l'id minore); questo, se è il secondo, si ferma.
    fn twin_resolve(&mut self, now: i64) {
        use prep_core::group::State;
        if self.study_state == State::Idle || !self.twin_active(now) {
            return;
        }
        // partita da sola: cede in silenzio (il tempo in comune l'ha già tolto `own_overlap`)
        if self.study_auto {
            self.auto_end(now);
            return;
        }
        let Some((dev, _, raw_since, _)) = self.twin.clone() else { return };
        // confronto nell'orologio locale (già convertito in `own_devs`)
        let since = self.own_devs.get(&dev).map(|(s, _)| s.since).unwrap_or(raw_since);
        let mine = self.session_start;
        let i_yield = since > 0 && (mine > since || (mine == since && self.device_id() > dev));
        if i_yield {
            // il tratto studiato qui insieme all'altro dispositivo conta una volta sola: lo tiene
            // la sessione partita prima. Partita dopo, questa è tutta in comune: si toglie
            // esattamente quanto ha aggiunto (anche se ora è al pit stop, con i moltiplicatori di
            // ogni tratto, senza le soste), non lo studio fatto qui prima
            self.study_flush(now);
            if !self.study_log.sess_undo(mine, &Local) && self.study_state == State::Studying {
                // sessione aperta da una versione senza registro: il tratto in comune
                let from = mine.max(since).min(now);
                let mult = self.score_now(now).mult;
                if now > from {
                    self.study_log.sub_span(from, now, mult, &Local);
                }
            }
            let _ = self.study_log.save(&self.store.base);
            // la propria macchina torna subito dove deve (non resta avanti col tempo tolto)
            let me = self.user_id();
            self.car_track.remove(&me);
            // ceduta da sola: la sessione continua di là, niente bandiera gialla
            self.study_set_by(State::Idle, false);
            self.toast("Sessione già aperta su un altro dispositivo: ti accodi");
            // con la concentrazione attiva là: subito il foglio per unirsi (stessa fine, app e
            // pit stop scelti qui)
            if !self.focus_on && self.twin_focus_until(now).is_some() {
                self.focus_setup(true);
            }
        }
    }

    /// Collega la stanza del gruppo attivo (o chiude se non ce n'è).
    pub(super) fn group_connect(&mut self) {
        let Some(g) = self.groups.active() else {
            self.close_session(Sess::Group);
            self.refresh_group();
            return;
        };
        let room = prep_core::group::room(&g.code);
        self.gdiag.for_group(&g.code);
        let device = self.device_id();
        let engine = p2p::Engine::new(&device, &self.display_name(), Self::device_label()).share_only(vec![]);
        self.open_session(Sess::Group, room, engine, String::new(), String::new());
        self.cards_sent = 0;
        // gruppo diverso (o rientro): la sua prima richiesta di entrare va conservata sui relay
        self.join_req_sent = 0;
        self.card_stored.0 = 0;
        self.refresh_group();
    }

    pub(super) fn group_create(&mut self, name: &str) {
        let name =
            if name.trim().is_empty() { format!("Gruppo di {}", self.display_name()) } else { name.trim().to_string() };
        let code = prep_core::group::new_code();
        self.groups.join(&code, &name, Self::now_secs());
        let me = self.user_id();
        if let Some(g) = self.groups.active_mut() {
            // chi crea il gruppo ne è l'amministratore e firma subito le impostazioni iniziali
            g.admin = me.clone();
            g.info_at = Self::now_secs();
            g.sign_current_info();
            // gruppi nuovi: si entra su approvazione (chiave del gruppo, epoca 1)
            let _ = g.rekey(&me, &[], Self::now_secs());
        }
        let _ = self.groups.save(&self.store.base);
        self.group_connect();
        self.group_send_info_stored();
        // il foglio «Invita»: codice ben visibile, da copiare o condividere col link
        self.ui().global::<AppState>().set_inv_open(true);
    }

    pub(super) fn group_join(&mut self, text: &str) {
        match prep_core::group::parse_invite_full(text) {
            Some((code, name, pk)) => {
                self.groups.join_with_pk(&code, &name, &pk, Self::now_secs());
                let _ = self.groups.save(&self.store.base);
                self.group_connect();
                self.ui().global::<AppState>().set_group_join_text(ss(""));
                self.toast("Codice accettato: mi collego al gruppo…");
            }
            None => self.toast("Invito non valido: incolla il link o il codice di 16 caratteri"),
        }
    }

    pub(super) fn group_select(&mut self, code: &str) {
        if self.groups.groups.iter().any(|g| g.code == code) {
            self.groups.active = code.to_string();
            let _ = self.groups.save(&self.store.base);
            self.group_connect();
        }
    }

    pub(super) fn group_leave(&mut self, code: &str) {
        let name = self.groups.groups.iter().find(|g| g.code == code).map(|g| g.name.clone()).unwrap_or_default();
        self.open_dialog(
            Dialog::LeaveGroup(code.to_string()),
            &format!("Uscire da «{name}»?"),
            "Per rientrare servirà di nuovo l'invito.",
            "Esci",
        );
    }

    pub(super) fn group_leave_now(&mut self, code: &str) {
        self.groups.leave(code);
        let _ = self.groups.save(&self.store.base);
        self.group_connect();
    }

    /// Link d'invito: lo si condivide (Android, web) e resta visibile per copiarlo.
    pub(super) fn group_invite(&mut self) {
        let Some(g) = self.groups.active() else { return };
        let link = prep_core::group::invite_link_pinned(&g.code, &g.name, &g.admin_pk);
        self.ui().global::<AppState>().set_group_link(ss(&link));
        let text = format!(
            "Studiamo insieme su Tremendous Preparator! Entra nel gruppo «{}» con il codice {}\n(oppure apri {link})",
            g.name, g.code
        );
        if crate::share_text(&text) {
            self.ui().global::<AppState>().set_inv_open(false);
        } else {
            self.toast("Condivisione non disponibile: usa «Copia codice»");
        }
    }

    pub(super) fn study_set(&mut self, state: prep_core::group::State) {
        self.study_set_by(state, true);
    }

    /// Come [`Self::study_set`]; con `scelta` falso la sessione si chiude senza che l'abbia
    /// deciso chi studia: il bonus della concentrazione resta.
    pub(super) fn study_set_by(&mut self, state: prep_core::group::State, scelta: bool) {
        use prep_core::group::State;
        let now = Self::now_secs();
        // il cronometro partito da solo lascia il posto alla sessione vera, col suo ritmo
        if self.study_auto {
            self.auto_end(now);
            if state != State::Studying {
                return;
            }
        }
        // già ai box: un secondo «Pit stop» (notifica, tocco doppio) non fa ripartire il conto
        if state == State::Pause && self.study_state == State::Pause {
            return;
        }
        // una sola sessione per account: se è aperta su un altro proprio dispositivo, si
        // continua lì
        if self.study_state == State::Idle && state != State::Idle && self.twin_stoppable(now).is_some() {
            self.toast("Sessione già aperta su un altro dispositivo: continua lì o terminala");
            return;
        }
        // «Termina» qui, accodati alla sessione dell'altro proprio dispositivo: si chiude là (come
        // col suo «Termina»), e con lei il blocco dopo la scadenza su tutti e due
        if self.study_state == State::Idle && state == State::Idle {
            if let Some((dev, since)) = self.twin_stoppable(now) {
                self.stop_twin(dev, since);
                return;
            }
        }
        self.study_flush(now);
        let mut pit_len = None;
        if let Some(t) = self.pit_since.take() {
            let secs = (now - t).clamp(0, 12 * 3600) as u64;
            pit_len = Some(secs);
            if secs > 0 {
                self.study_log.add_pit(Local::now().date_naive(), secs);
                let _ = self.study_log.save(&self.store.base);
            }
        }
        if state == State::Pause {
            self.pit_since = Some(now);
        }
        // nuova sessione: l'attività riparte da zero (finché non si apre qualcosa, vale l'esame)
        if self.study_state == State::Idle && state == State::Studying {
            crate::ask_notify(); // il cronometro sta in una notifica
            self.last_doing.clear();
            self.session_start = now;
            self.touch = (now, false);
            // da qui si annota quanto aggiunge la sessione (si toglie esatto se poi cede)
            self.study_log.sess_begin(now);
            let _ = self.study_log.save(&self.store.base);
        }
        self.touched();
        let ended = self.session_start;
        if state == State::Idle {
            self.session_start = 0;
            if self.study_log.sess.is_some() {
                self.study_log.sess_end(now);
                let _ = self.study_log.save(&self.store.base);
            }
        }
        // tratto di studio e suoi effetti (vedi prep_core::score)
        match (self.study_state, state) {
            (State::Idle, State::Studying) => {
                self.run = self.auto.enter(now);
            }
            (State::Pause, State::Studying) => {
                let pit_start = now - pit_len.unwrap_or(0) as i64;
                self.run.resume(pit_start, now);
            }
            (State::Studying, State::Pause) => self.run.pause(now),
            (_, State::Idle) => self.run = Default::default(),
            _ => {}
        }
        // bandiera gialla: «Termina» col blocco di concentrazione ancora attivo (e rientro)
        if (state == State::Idle && scelta) || (state == State::Studying && self.study_state == State::Idle) {
            self.study_log.focus_session(now, state == State::Studying);
            let _ = self.study_log.save(&self.store.base);
        }
        self.study_state = state;
        self.study_since = (state == State::Studying).then_some(now);
        self.study_seg = (state == State::Studying).then(|| self.seg_mults(now));
        self.save_study_session(now);
        self.study_notified = (0, -1);
        // concentrazione: il servizio Android sa se si studia (solo «Termina» libera il telefono)
        crate::focus::session(match state {
            State::Idle => 0,
            State::Studying => 1,
            State::Pause => 2,
        });
        self.group_send();
        // e la scheda conservata sui relay, subito: se l'app si chiude ora i totali restano
        self.group_store_card(Self::now_secs());
        self.refresh_group();
        // promemoria: il tempo in pista è studio anche senza quiz
        self.refresh_today_time();
        self.write_reminder();
        if state == State::Idle && self.touch.1 {
            self.touch.1 = false;
            self.ask_worked(ended);
        }
    }

    /// Lo stato che vedono gli altri, la notifica e la gara: col cronometro partito da solo si è
    /// al paddock (in pista si compare solo scendendoci a mano).
    pub(super) fn shown_state(&self) -> prep_core::group::State {
        if self.study_auto {
            prep_core::group::State::Idle
        } else {
            self.study_state
        }
    }

    /// Che cosa si sta studiando sullo schermo, con la risposta o il punto del libro: finché
    /// cambia, si studia. `None` se non c'è niente aperto (o l'app è in secondo piano).
    fn auto_what(&self) -> Option<String> {
        if self.read_hidden {
            return None;
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let page = st.get_page();
        let mut s = String::new();
        if let Some(q) = self.quiz.as_ref().filter(|_| page == P_QUIZ) {
            let i = q.idx;
            s = format!("q{i} {:?} {} {} {:?}", encode_given(&q.given[i]), q.checked[i], q.unsure[i], q.why[i]);
        }
        if let Some(c) = self.cards.as_ref().filter(|c| page == P_CARDS && c.idx < c.queue.len()) {
            s = format!("c{} {} {}", c.idx, c.flipped, c.unsure);
        }
        let reading = page == P_READER || st.get_side_study() == P_READER;
        // il libro accanto a una domanda: girare pagina è studiare. Da solo non fa partire il
        // cronometro: per libri e appunti si scende in pista
        if let Some(r) = self.reader.as_ref().filter(|_| reading && !s.is_empty()) {
            s.push_str(&format!(" r{} {}", r.pos, st.get_rd_scroll() as i32));
        }
        (!s.is_empty()).then_some(s)
    }

    /// Ogni secondo: il cronometro parte da solo con quiz e flashcard, e si ferma uscendo
    /// o dopo 5 minuti senza toccare niente. Mai sopra una sessione vera, qui o su un altro
    /// proprio dispositivo, né con un blocco di concentrazione in corso.
    fn auto_tick(&mut self, now: i64) {
        use prep_core::autorun::Step;
        use prep_core::group::State;
        let what = self.auto_what();
        match self.auto.beat(what, now) {
            Step::Stop(at) => self.auto_end(at),
            Step::Go if self.study_state == State::Idle && !self.focus_on && !self.twin_active(now) => {
                self.last_doing.clear();
                self.study_auto = true;
                self.session_start = now;
                self.study_log.sess_begin(now);
                self.run = self.auto.enter(now);
                self.study_state = State::Studying;
                self.study_since = Some(now);
                self.study_seg = Some(self.seg_mults(now));
                // si sta studiando: niente avviso per oggi
                self.write_reminder();
            }
            Step::Go => {}
        }
    }

    /// Ferma ad `at` il cronometro partito da solo: tempo e punti nel registro, il ritmo da parte
    /// per il prossimo quiz. Niente se la sessione è vera.
    pub(super) fn auto_end(&mut self, at: i64) {
        if !self.study_auto {
            return;
        }
        self.study_flush(at);
        self.auto.leave(std::mem::take(&mut self.run), at);
        self.study_auto = false;
        self.study_state = prep_core::group::State::Idle;
        (self.study_since, self.study_seg, self.session_start) = (None, None, 0);
        self.study_log.sess_end(at);
        let _ = self.study_log.save(&self.store.base);
        // i punti nuovi agli altri, anche a chi apre l'app dopo
        self.group_send();
        self.card_stored.0 = 0;
        self.group_store_card(Self::now_secs());
        self.refresh_today_time();
        self.write_reminder();
    }

    /// Avvisa una volta l'ora se nel gruppo attivo c'è un altro proprio dispositivo ma la sync P2P
    /// diretta non è attiva qui.
    pub(super) fn maybe_warn_sync(&mut self, now: i64) {
        if self.p2p.is_some()
            || self.dialog.is_some()
            || self.ui().global::<AppState>().get_legal_visible()
            || (self.sync_warned_at != 0 && now - self.sync_warned_at <= 3600)
        {
            return;
        }
        let me = self.user_id();
        let my_dev = self.device_id();
        let has_twin = self
            .groups
            .active()
            .and_then(|g| g.members.get(&me))
            .is_some_and(|m| m.devices.keys().any(|d| d != &my_dev));
        if has_twin {
            self.sync_warned_at = now;
            self.open_dialog(
                Dialog::Notice,
                "Collega i tuoi dispositivi",
                "Un altro tuo dispositivo è nel gruppo ma la sincronizzazione diretta non è attiva qui. Reinserisci la password una volta in Impostazioni › Dispositivi così i dispositivi restano collegati automaticamente e non contano le ore due volte.",
                "Ho capito",
            );
        }
    }

    /// Ogni secondo: cronometro, stato al gruppo ogni 10 s, circuito e classifica.
    pub(super) fn group_tick(&mut self) {
        let now = Self::now_secs();
        self.updates_check();
        self.auto_tick(now);
        if self.force_card_push && self.group.as_ref().is_some_and(|p| p.started) {
            self.force_card_push = false;
            self.hist_sent = 0;
            self.card_stored.0 = 0;
            self.group_send();
            self.group_store_card(now);
            self.own_card_tick(now, true);
        }
        let (on_devices, legal_visible) = {
            let ui = self.ui();
            let st = ui.global::<AppState>();
            (st.get_page() == P_SETTINGS && st.get_settings_sec() == 2, st.get_legal_visible())
        };
        if !self.sync_cache_checked
            && now - self.started_at >= 2
            && !on_devices
            && self.dialog.is_none()
            && !legal_visible
        {
            self.sync_cache_checked = true;
            self.maybe_warn_sync(now);
        }
        if !self.suspect_prompted && now - self.started_at >= 5 && self.dialog.is_none() && !legal_visible {
            self.suspect_prompted = true;
            let suspects = self.study_log.suspect_phantom_days(&Local);
            if !suspects.is_empty() {
                let mut lines: Vec<String> = suspects
                    .iter()
                    .take(4)
                    .map(|(d, act, _)| {
                        let label = if d.len() == 10 { format!("{}/{}", &d[8..10], &d[5..7]) } else { d.clone() };
                        format!("• {label} · {act} (6 h 00 min)")
                    })
                    .collect();
                if suspects.len() > 4 {
                    lines.push(format!("• … e altri {} giorni", suspects.len() - 4));
                }
                lines.push(String::new());
                lines.push(
                    "Questi giorni potrebbero contenere 6 ore contate per errore dal vecchio timer. Premi «Rimuovi 6 h» per correggerli, oppure «Annulla» per tenerli così."
                        .to_string(),
                );
                let pairs: Vec<(String, String)> = suspects.into_iter().map(|(d, a, _)| (d, a)).collect();
                self.open_dialog(
                    Dialog::RepairSuspect(pairs),
                    "Controllo ore di studio",
                    &lines.join("\n"),
                    "Rimuovi 6 h",
                );
            }
        }
        if !self.study_auto && self.study_state == prep_core::group::State::Studying {
            if let Some(t) = self.study_since {
                let focus_until = if self.focus_on {
                    self.local_focus_until().max(self.study_log.focus.as_ref().map(|b| b.until).unwrap_or(0))
                } else {
                    self.study_log.focus.as_ref().filter(|b| b.until > t).map(|b| b.until).unwrap_or(0)
                };
                match prep_core::group::classify_study_gap(t, now, focus_until, &Local) {
                    prep_core::group::GapAction::Keep(_) => {}
                    prep_core::group::GapAction::Abandon(cap_end) => {
                        if cap_end > t {
                            self.study_flush(cap_end);
                        }
                        if self.study_log.sess.is_some() {
                            self.study_log.sess_end(cap_end);
                            let _ = self.study_log.save(&self.store.base);
                        }
                        self.study_since = None;
                        self.touch = (now, false);
                        self.study_set_by(prep_core::group::State::Idle, false);
                        self.card_stored.0 = 0;
                        self.toast("Sessione rimasta aperta troppo a lungo: chiusa senza contare l'assenza");
                    }
                    prep_core::group::GapAction::AskStop(end) => {
                        self.study_flush(end);
                        self.study_since = None;
                        self.touch.1 = true;
                        self.study_set_by(prep_core::group::State::Idle, false);
                    }
                }
            }
        }
        self.reading_tick();
        self.podium_retry();
        // gruppi cambiati qui (creati, lasciati, rinominati, nuova foto): lo si dice subito agli
        // altri propri dispositivi
        // (anche il proprio studio: gli altri propri dispositivi sommano i tempi)
        // firma leggera: le foto (anche centinaia di kB) contano solo per lunghezza e data
        let refs: Vec<_> = self
            .groups
            .refs()
            .into_iter()
            .map(|mut r| {
                r.photo = r.photo.len().to_string();
                r
            })
            .collect();
        // anche malus e concentrazione rotta: gli altri propri dispositivi devono saperlo subito
        let sig = serde_json::to_string(&(
            refs,
            &self.groups.left,
            self.study_log.total(),
            self.study_log.past.len(),
            self.study_log.debuff_until,
            self.study_log.focus_broken,
        ))
        .unwrap_or_default();
        if sig != self.groups_sig {
            let first = self.groups_sig.is_empty();
            self.groups_sig = sig;
            if !first && self.p2p.as_ref().is_some_and(|p| p.started) {
                self.with_engine(Sess::Sync, |e, c| e.reannounce(c));
            }
        }
        self.focus_follow_twin(now);
        if self.groups_dirty && now - self.groups_saved >= 30 {
            self.groups_dirty = false;
            self.groups_saved = now;
            let _ = self.groups.save(&self.store.base);
        }
        self.study_notify(now);
        // l'ora del giro della sera arriva anche ad app aperta
        if now % 30 == 0 {
            self.refresh_now();
        }
        self.study_settle(now);
        if self.study_since.is_some_and(|t| now - t >= 15) {
            self.study_flush(now);
        }
        // tratti arrivati da una OwnCard senza skew live fresco: dopo 5 s si applicano lo stesso
        let due_devs: Vec<String> =
            self.pending_overlap.iter().filter(|(_, (_, due))| now >= *due).map(|(d, _)| d.clone()).collect();
        for dev in due_devs {
            if let Some((raw, _)) = self.pending_overlap.remove(&dev) {
                let skew = self.own_skew.get(&dev).map(|s| s.secs()).unwrap_or(0);
                let shifted: Vec<(i64, i64)> = raw
                    .into_iter()
                    .filter(|(a, b)| *a > 0 && *b > *a)
                    .map(|(a, b)| (a.saturating_add(skew), b.saturating_add(skew)))
                    .collect();
                if !shifted.is_empty() {
                    self.own_overlap(&dev, &shifted, now);
                }
            }
        }
        // cambi visibili in gara (moltiplicatore, effetti, ritmo, sosta, attività): subito agli
        // altri, al più ogni 2 s; il resto viaggia comunque ogni 10 s
        let live = self.group.as_ref().is_some_and(|p| p.started) || self.p2p.as_ref().is_some_and(|p| p.started);
        if live {
            let s = self.my_group_status(now, false);
            // anche la fine della concentrazione: allungata qui, gli altri propri dispositivi
            // nella stessa sessione si allineano subito
            let fu = if self.focus_on { self.local_focus_until() } else { 0 };
            let sig = format!(
                "{fu}|{:?}|{}|{}|{}|{}|{}|{}",
                s.state,
                (s.mult * 100.0).round() as i32,
                s.fx,
                (s.level * 20.0).round() as i32,
                (s.plan * 20.0).round() as i32,
                s.pit_since,
                s.doing
            );
            // un moltiplicatore nuovo cambia la velocità sulla pista degli altri: parte dopo 1 s
            // (cambia a scatti, di rado); il resto al più ogni 2 s
            let mult = (s.mult * 100.0).round() as i32;
            let gap = if mult != self.race_mult { 1 } else { 2 };
            if sig != self.race_sig && now - self.group_last_send >= gap {
                self.race_sig = sig;
                self.race_mult = mult;
                self.group_send();
            }
        }
        // a riposo (nessuno in pista) lo stato basta ogni 20 s (la presenza ne regge due persi)
        if (self.group.is_some() || self.p2p.is_some()) && now - self.group_last_send >= self.status_gap(now) {
            self.group_send();
        }
        if self.cards_due != 0 && now >= self.cards_due {
            self.cards_due = 0;
            if now - self.cards_sent >= 10 {
                self.group_send_cards_of(true);
            }
        }
        self.own_card_tick(now, false);
        self.locker_tell_tick(now);
        if now % 15 == 0 {
            self.group_snapshot_tick(now);
        }
        self.refresh_sync_ui();
        if self.group.is_some() && now - self.info_sent >= 30 {
            self.group_send_info();
        }
        self.group_store_card(now);
        self.refresh_group();
        self.refresh_focus();
    }

    /// Ogni quanto si ripete lo stato: 10 s se qualcuno è in pista (o ai box), o se c'è un
    /// «Termina» in coda per l'altro proprio dispositivo; 20 s a riposo.
    fn status_gap(&self, now: i64) -> i64 {
        use prep_core::group::{State, TRACK_GRACE_SECS};
        if self.shown_state() != State::Idle || self.twin_stop.is_some() {
            return 10;
        }
        let racing = self.groups.active().is_some_and(|g| {
            g.members
                .values()
                .flat_map(|m| m.devices.values())
                .any(|d| d.status.state != State::Idle && now - d.last_seen < TRACK_GRACE_SECS && !d.from_card)
        });
        if racing {
            10
        } else {
            20
        }
    }

    // ---------- gruppo: amministratore, foto, avvisi ----------

    pub(super) fn is_group_admin(&mut self) -> bool {
        let me = self.user_id();
        self.groups.active().is_some_and(|g| !g.admin.is_empty() && g.admin == me)
    }

    /// Può rinominare il gruppo o cambiarne la foto (vedi `Group::can_admin`).
    pub(super) fn can_admin_group(&mut self) -> bool {
        let me = self.user_id();
        self.groups.active().is_some_and(|g| g.can_admin(&me))
    }

    /// Nei gruppi precedenti all'amministratore, chi agisce per primo lo diventa.
    pub(super) fn claim_legacy_admin(&mut self) {
        let me = self.user_id();
        if let Some(g) = self.groups.active_mut() {
            if g.legacy() {
                g.admin = me;
                g.ensure_admin_keys();
            }
        }
    }

    /// L'amministratore ripete ogni tanto le impostazioni del gruppo (nome, foto, rimossi):
    /// così le ricevono anche i nuovi arrivati.
    pub(super) fn group_send_info(&mut self) {
        self.group_send_info_as(false);
    }

    /// Impostazioni del gruppo da conservare sui relay (48 ore): arrivano anche a chi ora è
    /// offline, compreso chi è stato rimosso.
    pub(super) fn group_send_info_stored(&mut self) {
        if self.is_group_admin() {
            if let Some(g) = self.groups.active_mut() {
                // gruppo di prima delle firme: la chiave nasce qui (se un altro proprio dispositivo ne ha
                // già una, arriva con la sincronizzazione e non se ne crea un'altra)
                if (!g.admin_sk.is_empty() || g.admin_pk.is_empty())
                    && (g.admin_pk.is_empty() || g.admin_sig.is_empty())
                {
                    g.sign_current_info();
                    let _ = self.groups.save(&self.store.base);
                }
            }
        }
        let Some(msg) = self.groups.active().and_then(|g| g.info_msg()) else { return };
        self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(msg, true)]);
    }

    /// `relay` = anche chi non è amministratore ripete le ultime impostazioni ricevute (a un
    /// dispositivo appena arrivato, che altrimenti aspetterebbe l'amministratore).
    pub(super) fn group_send_info_as(&mut self, relay: bool) {
        self.info_sent = Self::now_secs();
        let is_admin = self.is_group_admin();
        if is_admin {
            if let Some(g) = self.groups.active_mut() {
                // gruppo di prima delle firme: la chiave nasce qui (se un altro proprio dispositivo ne ha
                // già una, arriva con la sincronizzazione e non se ne crea un'altra)
                if (!g.admin_sk.is_empty() || g.admin_pk.is_empty())
                    && (g.admin_pk.is_empty() || g.admin_sig.is_empty())
                {
                    g.sign_current_info();
                    let _ = self.groups.save(&self.store.base);
                }
            }
        }
        if !is_admin && !relay {
            return;
        }
        let Some(msg) = self.groups.active().and_then(|g| g.info_msg()) else { return };
        self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(msg, false)]);
    }

    /// Ripete al gruppo le schede di chi ora non è collegato (tempi, punti, stato, foto,
    /// mappa di calore): così le ha anche chi non l'ha mai incontrato. Al massimo ogni 20 s.
    pub(super) fn group_send_cards(&mut self) {
        let now = Self::now_secs();
        if now - self.cards_sent < 20 {
            return;
        }
        self.group_send_cards_of(false);
    }

    /// A chi è appena arrivato: le schede di tutti, subito (al più ogni 2 s: vanno a tutta la
    /// stanza, servono anche a chi arriva insieme).
    fn group_send_cards_to_new(&mut self) {
        if Self::now_secs() - self.cards_sent < 2 {
            return;
        }
        self.group_send_cards_of(true);
    }

    /// Tocca a questo dispositivo ripetere le schede a `newcomer`: è quello con l'id minore tra
    /// i dispositivi del gruppo collegati ora (escluso chi è arrivato).
    fn cards_first(&mut self, newcomer: &str, now: i64) -> bool {
        let me = self.device_id();
        let Some(g) = self.groups.active() else { return true };
        !g.members.values().flat_map(|m| m.devices.iter()).any(|(dev, d)| {
            dev.as_str() != newcomer
                && dev.as_str() < me.as_str()
                && now - d.last_seen < prep_core::group::ONLINE_SECS
                && !d.from_card
        })
    }

    /// L'ultimo membro rimasto collegato lascia sui relay le schede di tutto il gruppo (48 ore,
    /// cifrate per il gruppo): chi apre l'app dopo le trova anche se nessuno è online. Di nuovo
    /// solo quando cambiano, o ogni 6 ore.
    pub(super) fn group_snapshot_tick(&mut self, now: i64) {
        if !self.group.as_ref().is_some_and(|p| p.started) {
            return;
        }
        let me = self.device_id();
        let Some(g) = self.groups.active() else { return };
        let others_online = g
            .members
            .values()
            .flat_map(|m| m.devices.iter())
            .any(|(dev, d)| *dev != me && now - d.last_seen < prep_core::group::ONLINE_SECS && !d.from_card);
        if others_online {
            return;
        }
        let cards = g.cards_all(now, &me);
        if cards.is_empty() {
            return;
        }
        let sig: String = cards.iter().map(|c| format!("{}:{},", c.dev, c.seen)).collect();
        let (at, last) = &self.snap;
        if (*last == sig && now - at < 6 * 3600) || (*at != 0 && now - at < 60) {
            return;
        }
        self.snap = (now, sig);
        let msgs: Vec<_> = prep_core::group::card_chunks(cards, CARDS_BYTES)
            .into_iter()
            .map(|cards| prep_core::group::GroupMsg::Cards { cards })
            .collect();
        self.with_engine(Sess::Group, move |e, _| {
            msgs.into_iter().enumerate().map(|(i, m)| e.group_card(m, &format!("all{i}"))).collect()
        });
    }

    pub(super) fn group_send_cards_of(&mut self, all: bool) {
        let now = Self::now_secs();
        if self.group.is_none() {
            return;
        }
        let me = self.device_id();
        let Some(g) = self.groups.active() else { return };
        let cards = if all { g.cards_all(now, &me) } else { g.cards(now, &me) };
        if cards.is_empty() {
            return;
        }
        self.cards_sent = now;
        let msgs: Vec<_> = prep_core::group::card_chunks(cards, CARDS_BYTES)
            .into_iter()
            .map(|cards| prep_core::group::GroupMsg::Cards { cards })
            .collect();
        self.with_engine(Sess::Group, move |e, _| msgs.into_iter().map(|m| e.group_msg(m, false)).collect());
    }

    /// Lascia sui relay la propria scheda (una sola per dispositivo, la più recente, che scade
    /// dopo 48 ore): chi apre l'app quando questo dispositivo è spento la trova lo stesso.
    /// Subito a ogni cambio di stato (fine sessione compresa: i totali di fine giornata restano
    /// giusti anche per chi apre l'app dopo), ogni 2 minuti in pista o ai box, ogni 10 da fermi.
    pub(super) fn group_store_card(&mut self, now: i64) {
        if !self.group.as_ref().is_some_and(|p| p.started) {
            return;
        }
        let (at, state) = self.card_stored;
        let every = if self.shown_state() == prep_core::group::State::Idle { 600 } else { 120 };
        let due = now - at >= every || (state != self.shown_state() && now - at >= 2);
        if !due {
            return;
        }
        self.card_stored = (now, self.shown_state());
        let mut status = self.my_group_status(now, true);
        self.hide_if_alone(&mut status);
        let card = prep_core::group::Card { dev: self.device_id(), seen: now, status };
        let msg = prep_core::group::GroupMsg::Cards { cards: vec![card] };
        self.with_engine(Sess::Group, move |e, _| vec![e.group_card(msg, "me")]);
    }

    pub(super) fn group_msg_in(&mut self, from: String, msg: prep_core::group::GroupMsg) {
        use prep_core::group::{Inner, Reaction};
        let now = Self::now_secs();
        let me = self.user_id();
        // la foto del gruppo si chiede a chi ha mandato le impostazioni
        if let prep_core::group::GroupMsg::Info { photo, .. } = &msg {
            if !photo.is_empty() && crate::photo::valid_hash(photo) {
                self.photo_src.insert(photo.clone(), from.clone());
            }
        }
        let gname = self.groups.active().map(|g| g.name.clone()).unwrap_or_default();
        // diagnostica: chi manda e, per i sigillati, con quale chiave
        self.gdiag.heard(&from, now);
        let sealed = match &msg {
            prep_core::group::GroupMsg::Sealed { epoch, .. } => Some(*epoch),
            _ => None,
        };
        self.gdiag.kind(&from, msg_kind(&msg), now);
        let mine = self.groups.active().map(|g| (g.epoch, g.key.is_empty())).unwrap_or((0, true));
        let info = matches!(msg, prep_core::group::GroupMsg::Info { .. });
        match self.groups.control_in(&me, msg, now) {
            Reaction::None => {
                // amministratore: impostazioni vecchie di un altro proprio dispositivo possono
                // aver aggiunto rimozioni da ricordare (o un cambio di chiave da fare)
                if info && self.is_group_admin() {
                    let _ = self.groups.save(&self.store.base);
                }
                if let Some(e) = sealed {
                    let why = if mine.1 {
                        "sigillato ma io non ho la chiave"
                    } else if e > mine.0 {
                        "chiave più nuova della mia"
                    } else if e < mine.0 {
                        // dal vivo: gli si ripete la consegna dell'epoca corrente (la apre solo
                        // chi ne ha una casella), anche se l'amministratore non c'è
                        if self.group_live {
                            if let Some(k) = self.groups.active_mut().and_then(|g| g.catch_up(now)) {
                                let _ = self.groups.save(&self.store.base);
                                self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(k, false)]);
                            }
                        }
                        "chiave vecchia (epoca precedente alla mia)"
                    } else {
                        "sigillato che non si apre"
                    };
                    self.gdiag.drop(&from, why, now);
                }
            }
            Reaction::Open(Inner::Status { status }) => {
                self.group_status_in(Sess::Group, from, status, !self.group_live)
            }
            Reaction::Open(Inner::Msg { msg }) | Reaction::Plain(msg) => self.group_msg_open(from, msg),
            Reaction::Applied { gone } => {
                let _ = self.groups.save(&self.store.base);
                for n in gone {
                    self.toast(format!("«{n}» è stato tolto dal gruppo dall'amministratore"));
                }
                // lo si ripete agli altri: arriva anche se l'amministratore non c'è più
                self.group_send_info_as(true);
                // gruppo appena diventato su approvazione: senza chiave si chiede subito
                self.group_request_key(now);
                self.refresh_group();
            }
            Reaction::Removed { name } => {
                let _ = self.groups.save(&self.store.base);
                self.group_connect();
                self.toast(format!("L'amministratore ti ha tolto dal gruppo «{name}»"));
            }
            Reaction::Request { name } => {
                let _ = self.groups.save(&self.store.base);
                crate::notify_now(&format!("Studio di gruppo · {gname}\n{name} chiede di entrare nel gruppo"));
                self.refresh_group();
            }
            Reaction::Send(k) => {
                let _ = self.groups.save(&self.store.base);
                self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(k, false)]);
            }
            Reaction::Joined { first } => {
                let _ = self.groups.save(&self.store.base);
                self.join_req_sent = 0;
                if first {
                    crate::notify_now(&format!("Studio di gruppo · {gname}\nSei entrato nel gruppo"));
                    self.toast(format!("Sei entrato in «{gname}»"));
                }
                // ci si ricollega: i relay ripetono quello che conservano (schede degli altri,
                // avvisi), arrivato prima della chiave e scartato perché non si poteva aprire.
                // Riprendere la stessa consegna non fa niente: niente giri
                self.group_connect();
                self.group_joined_closed();
                self.refresh_group();
            }
            // qualcuno ha un'altra chiave con la stessa epoca: si ripete la propria consegna e si
            // richiede la chiave (vince ovunque la stessa, vedi `Group::keys_in`)
            Reaction::Heal(msgs) => {
                self.gdiag.drop(&from, "sigillato che non si apre", now);
                let _ = self.groups.save(&self.store.base);
                if !msgs.is_empty() {
                    self.with_engine(Sess::Group, move |e, _| {
                        msgs.into_iter().map(|m| e.group_msg(m, false)).collect()
                    });
                }
                self.group_request_key(now);
            }
            // chiave cambiata mentre si era via: la si chiede di nuovo (al più una volta al minuto)
            Reaction::AskKey => {
                self.gdiag.drop(&from, "chiave più nuova della mia", now);
                self.group_request_key(now);
            }
        }
    }

    /// Messaggi del gruppo (in chiaro nei gruppi aperti, aperti dal sigillo in quelli su approvazione).
    fn group_msg_open(&mut self, from: String, msg: prep_core::group::GroupMsg) {
        use prep_core::group::GroupMsg;
        let now = Self::now_secs();
        let me = self.user_id();
        match msg {
            GroupMsg::Info { .. } | GroupMsg::JoinReq { .. } | GroupMsg::Keys { .. } | GroupMsg::Sealed { .. } => {}
            GroupMsg::Cards { cards } => {
                let me = self.device_id();
                // qualcun altro ha già ripetuto le schede: non serve farlo anche da qui
                if cards.iter().any(|c| c.dev != from) {
                    self.cards_due = 0;
                    self.cards_sent = now;
                }
                let Some(g) = self.groups.active_mut() else { return };
                let mut changed = false;
                for c in cards.into_iter().take(prep_core::group::MAX_CARDS_IN).filter(|c| c.dev != me) {
                    let photo = c.status.photo.clone();
                    let first_hand = c.dev == from;
                    let (cdev, cat) = (c.dev.clone(), c.status.at);
                    let known = g.members.values().filter_map(|m| m.devices.get(&cdev)).map(|d| d.status.at).max();
                    let applied = g.card_in_from(c, now, first_hand);
                    if !applied && known.is_none_or(|k| cat > k) {
                        self.gdiag.drop(&cdev, "scheda più nuova non applicata", now);
                    }
                    if applied {
                        changed = true;
                        // la foto si chiede a chi ha mandato la scheda (se manca)
                        if !photo.is_empty() && crate::photo::valid_hash(&photo) {
                            if self.photo_src.len() >= 256 && !self.photo_src.contains_key(&photo) {
                                self.photo_src.clear();
                            }
                            self.photo_src.entry(photo).or_insert_with(|| from.clone());
                        }
                    }
                }
                if changed {
                    self.groups_dirty = true;
                    self.refresh_group();
                }
                self.maybe_warn_sync(now);
            }
            GroupMsg::PhotoGet { hash } => self.photo_send(Sess::Group, from, hash),
            GroupMsg::Photo { hash, data } => {
                use base64::Engine as _;
                let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data.as_bytes()) else { return };
                self.group_photo_in(from, hash, bytes);
            }
            GroupMsg::Ping { id: _, from: ping_from, name, to, at, pit: _ } => {
                // rifiuta timestamp futuri (> now + 300) per impedire la soppressione permanente di ping_seen
                if ping_from == me
                    || !(to.is_empty() || to == me)
                    || at > now + 300
                    || now.saturating_sub(at) > p2p::STORED_TTL
                {
                    return;
                }
                let Some(g) = self.groups.active_mut() else { return };
                if at <= g.ping_seen || g.blocked(&ping_from, &from, &[]) {
                    return;
                }
                // verifica che il dispositivo mittente appartenga a un membro attivo noto (niente spoofing del nome)
                let Some(member) = g.members.get(&ping_from) else { return };
                if !member.devices.is_empty() && !member.devices.contains_key(&from) {
                    return;
                }
                let sender_name: String = if !member.status.name.is_empty() {
                    member.status.name.clone()
                } else {
                    name.trim().chars().take(60).collect()
                };
                g.ping_seen = at;
                let gname = g.name.clone();
                let _ = self.groups.save(&self.store.base);
                let late = now - at > 120;
                let text = match self.study_state {
                    prep_core::group::State::Studying => return,
                    prep_core::group::State::Pause => format!("{sender_name} ti richiama dai box: torna in pista!"),
                    prep_core::group::State::Idle => format!("{sender_name} ti chiama in pista: è ora di studiare!"),
                };
                let when = if late {
                    chrono::DateTime::from_timestamp(at, 0)
                        .map(|d| format!(" (alle {})", d.with_timezone(&Local).format("%H:%M")))
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                crate::notify_now(&format!("Studio di gruppo · {gname}\n{text}{when}"));
                self.toast(format!("{text}{when}"));
            }
        }
    }

    /// Manda una foto a chi la chiede, direttamente (al massimo una volta ogni 3 s per foto e
    /// richiedente).
    pub(super) fn photo_send(&mut self, k: Sess, from: String, hash: String) {
        if !crate::photo::valid_hash(&hash) {
            return;
        }
        // le strade dello study day viaggiano sullo stesso canale
        let strada = if k == Sess::Group { self.sday_parte(&hash) } else { None };
        let known = strada.is_some()
            || self.store.settings().photo == hash
            || self
                .groups
                .active()
                .is_some_and(|g| g.photo == hash || g.members.values().any(|m| m.status.photo == hash));
        if !known {
            return;
        }
        let now = Self::now_secs();
        let key = format!("{hash}>{from}");
        if self.photo_sent.get(&key).is_some_and(|t| now - t < 3) {
            return;
        }
        if let Some(bytes) = strada.or_else(|| crate::photo::load(&self.store.base, &hash)) {
            if self.photo_sent.len() >= 256 && !self.photo_sent.contains_key(&key) {
                self.photo_sent.retain(|_, t| now - *t < 60);
                if self.photo_sent.len() >= 256 {
                    self.photo_sent.clear();
                }
            }
            self.photo_sent.insert(key, now);
            self.with_engine(k, move |e, _| vec![e.group_photo(Some(&from), &hash, bytes)]);
        }
    }

    /// Profilo di un altro proprio dispositivo: se la sua foto è più recente diventa anche
    /// la nostra (o si toglie, se lì è stata tolta); se manca il file lo si chiede a lui.
    pub(super) fn profile_in(&mut self, from: String, p: p2p::Profile, ts: i64, stored: bool) {
        self.unify_user_id(&p.uid, &p.prev, p.uid_since);
        let now = Self::now_secs();
        let now_ms = Utc::now().timestamp_millis();
        let live = !stored && self.sync_live;
        // Hello davvero live (dopo `EOSE` del relay, o da WebRTC/BT): stima lo scarto orologio
        // se non c'è uno Status live negli ultimi 20 s
        if live && ts > 0 {
            let entry = self.own_skew.entry(from.clone()).or_default();
            if !entry.fresh(now, 20) {
                entry.update(now_ms, ts * 1000 + 500);
            }
        }
        // tempo di studio: si sommano quelli di tutti i propri dispositivi
        if let Some(l) = p.study.clone() {
            let raw_spans = l.sessions.clone();
            let has_fresh_skew = self.own_skew.get(&from).is_some_and(|s| s.fresh(now, 60));
            if live || has_fresh_skew {
                let skew = self.own_skew.get(&from).map(|s| s.secs()).unwrap_or(0);
                let mut shifted: Vec<(i64, i64)> = raw_spans
                    .into_iter()
                    .filter(|(a, b)| *a > 0 && *b > *a)
                    .map(|(a, b)| (a.saturating_add(skew), b.saturating_add(skew)))
                    .collect();
                if let Some((pending, _)) = self.pending_overlap.remove(&from) {
                    for (a, b) in pending {
                        if a > 0 && b > a {
                            shifted.push((a.saturating_add(skew), b.saturating_add(skew)));
                        }
                    }
                }
                if !shifted.is_empty() {
                    self.own_overlap(&from, &shifted, now);
                }
            } else if !raw_spans.is_empty() {
                // OwnCard conservata senza ancora uno skew live fresco: rimanda 5 s
                let entry = self.pending_overlap.entry(from.clone()).or_insert_with(|| (Vec::new(), now + 5));
                entry.0.extend(raw_spans);
                entry.1 = entry.1.min(now + 5);
            }
            let my_dev = self.device_id();
            let changed = self.study_log.set_other(&from, l);
            let peers_before = self.study_log.dedup_peers.len();
            let today = Local::now().date_naive();
            let twin_cut = self.study_log.repair_phantom_with_twin(&from);
            let dedup_cut = self.study_log.dedup_historical_twin(&from, &my_dev, today);
            let cut = twin_cut + dedup_cut;
            let peers_changed = self.study_log.dedup_peers.len() != peers_before;
            if changed || cut > 0 || peers_changed {
                let _ = self.study_log.save(&self.store.base);
                if cut > 0 {
                    self.hist_sent = 0;
                    self.card_stored.0 = 0;
                    self.group_send();
                    self.group_store_card(now);
                    self.own_card_tick(now, true);
                    self.refresh_today_time();
                }
                if changed || cut > 0 {
                    self.refresh_group();
                }
            }
        }
        // gruppi: uguali su tutti i propri dispositivi, con nome e foto più recenti
        let before = self.groups.active.clone();
        if self.groups.merge_own(&p.groups, &p.left) {
            let _ = self.groups.save(&self.store.base);
            let photos: Vec<String> =
                self.groups.groups.iter().map(|g| g.photo.clone()).filter(|h| !h.is_empty()).collect();
            for h in photos {
                self.ask_own_photo(&from, &h);
            }
            if self.groups.active != before || self.group.is_none() {
                self.group_connect();
            }
            self.refresh_group();
        }
        if let Some(l) = p.locker.as_ref() {
            self.locker_in(l);
        }
        if let Some(a) = p.agenda.as_ref() {
            self.agenda_in(a);
        }
        let mut s = self.store.settings();
        let mine = if s.photo_at == 0 && !s.photo.is_empty() { 1 } else { s.photo_at };
        if p.at < mine || (p.at == mine && p.photo <= s.photo) {
            // a parità di istante vince l'hash maggiore, così tutti arrivano alla stessa foto
            if p.photo == s.photo && !p.photo.is_empty() {
                self.ask_own_photo(&from, &p.photo);
            }
            return;
        }
        s.photo = p.photo.clone();
        s.photo_at = p.at;
        let _ = self.store.save_settings(&s);
        if !p.photo.is_empty() {
            self.ask_own_photo(&from, &p.photo);
        }
        self.group_send();
        self.refresh_profile_photo();
        self.refresh_group();
    }

    /// Un altro proprio dispositivo usa un altro identificativo utente (per esempio è entrato in
    /// un gruppo prima di collegarsi): tutti passano allo stesso (vedi `pick_user_id`), e il
    /// vecchio va in `prev_ids` così gli altri membri del gruppo uniscono le due voci.
    pub(super) fn unify_user_id(&mut self, other: &str, other_prev: &[String], other_since: i64) {
        let mut s = self.store.settings();
        if s.user_id.is_empty() {
            let _ = self.user_id();
            s = self.store.settings();
        }
        let mine = s.user_id.clone();
        // un id lasciato apposta non torna; quello che l'altro ha lasciato per il suo, si segue
        if other.is_empty() || other == mine || s.prev_ids.iter().any(|p| p == other) {
            return;
        }
        let pick = if other_prev.contains(&mine) {
            other.to_string()
        } else {
            prep_core::group::pick_user_id_since(&mine, s.user_id_since, other, other_since).to_string()
        };
        if pick == mine || pick.is_empty() {
            return;
        }
        self.switch_user_id(pick.clone());
        if pick == other {
            let mut s = self.store.settings();
            s.user_id_since = other_since;
            let _ = self.store.save_settings(&s);
        }
    }

    /// «Usa il mio id della versione precedente»: migra solo localmente i gruppi già salvati
    /// dall'id legacy all'id rafforzato corrente (PBKDF2-600k), senza mai adottare né trasmettere
    /// l'hash SHA-256 veloce della password ai gruppi presenti o futuri.
    pub(super) fn adopt_legacy_id(&mut self) {
        let s = self.store.settings();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let password = st.get_legacy_password().to_string();
        st.set_legacy_password(ss(""));
        if s.username.trim().is_empty() || password.chars().count() < 8 {
            self.toast("Scrivi nome utente e password della sincronizzazione usati nella versione precedente");
            return;
        }
        let legacy = prep_core::group::legacy_user_id(&s.username, &password);
        let current = self.user_id();
        if legacy == current {
            self.toast("I tuoi gruppi usano già l'id corrente");
            return;
        }
        let found = self.groups.groups.iter().any(|g| g.admin == legacy || g.members.contains_key(&legacy));
        if !found {
            self.toast("Nessun gruppo locale trovato con l'id della versione precedente");
            return;
        }
        self.groups.rename_user(&legacy, &current);
        let now = Self::now_secs();
        for g in &mut self.groups.groups {
            if g.admin == current && !g.admin_sk.is_empty() {
                g.info_at = now.max(g.info_at + 1);
                g.sign_current_info();
            }
        }
        let _ = self.groups.save(&self.store.base);
        let mut s = self.store.settings();
        s.legacy_uid.clear();
        let _ = self.store.save_settings(&s);
        self.group_send_info();
        self.refresh_group();
        self.toast("Gruppi locali migrati al tuo id sicuro");
        self.refresh_profile_photo();
    }

    /// Passa a un altro id utente: il vecchio va in `prev_ids` (gli altri membri uniscono le
    /// voci), il nuovo ne esce.
    fn switch_user_id(&mut self, pick: String) {
        let mut s = self.store.settings();
        let mine = s.user_id.clone();
        s.prev_ids.retain(|p| *p != pick);
        if !mine.is_empty() && !s.prev_ids.contains(&mine) {
            s.prev_ids.push(mine.clone());
        }
        s.user_id = pick.clone();
        let _ = self.store.save_settings(&s);
        if !mine.is_empty() {
            self.groups.rename_user(&mine, &pick);
            // nei gruppi che si amministrano, le impostazioni firmate dicono il nuovo id
            let now = Self::now_secs();
            for g in &mut self.groups.groups {
                if g.admin == pick && !g.admin_sk.is_empty() {
                    g.info_at = now.max(g.info_at + 1);
                    g.sign_current_info();
                }
            }
            let _ = self.groups.save(&self.store.base);
        }
        self.uid_cache = None;
        self.group_send();
        self.group_send_info();
        // la scheda sui relay passa subito al nuovo id (il vecchio resta in `prev`)
        self.card_stored.0 = 0;
        self.group_store_card(Self::now_secs());
        self.refresh_group();
    }

    /// Chiede la foto `hash` al proprio dispositivo `from`, se manca (al massimo ogni 15 s).
    fn ask_own_photo(&mut self, from: &str, hash: &str) {
        if crate::photo::load(&self.store.base, hash).is_some() {
            return;
        }
        let now = Self::now_secs();
        let key = format!("own:{hash}");
        if self.photo_asked.get(&key).is_some_and(|t| now - t < 15) {
            return;
        }
        self.photo_asked.insert(key, now);
        let (to, msg) = (from.to_string(), prep_core::group::GroupMsg::PhotoGet { hash: hash.to_string() });
        self.with_engine(Sess::Sync, move |e, _| vec![e.group_msg_to(Some(&to), msg)]);
    }

    /// Foto profilo cambiata qui: la si annuncia agli altri propri dispositivi.
    fn profile_changed(&mut self) {
        let mut s = self.store.settings();
        s.photo_at = Self::now_secs().max(s.photo_at + 1);
        let _ = self.store.save_settings(&s);
        if self.p2p.as_ref().is_some_and(|p| p.started) {
            self.with_engine(Sess::Sync, |e, c| e.reannounce(c));
        }
    }

    /// Foto ricevuta: solo se richiesta o referenziata da profilo/gruppo/membro attivo, con hash valido e JPEG piccolo.
    pub(super) fn group_photo_in(&mut self, _from: String, hash: String, bytes: Vec<u8>) {
        if !crate::photo::valid_hash(&hash) {
            return;
        }
        if self.sday_parte_in(&hash, &bytes) {
            return;
        }
        let own_key = format!("own:{hash}");
        let expected = self.photo_asked.contains_key(&hash)
            || self.photo_asked.contains_key(&own_key)
            || self.store.settings().photo == hash
            || self.groups.groups.iter().any(|g| g.photo == hash || g.members.values().any(|m| m.status.photo == hash));
        if !expected {
            return;
        }
        if prep_core::group::photo_hash(&bytes) != hash || !crate::photo::valid_received(&bytes) {
            return;
        }
        if crate::photo::save(&self.store.base, &bytes).is_ok() {
            self.photo_asked.remove(&hash);
            self.photo_asked.remove(&own_key);
            self.refresh_profile_photo();
            self.refresh_group();
        }
    }

    /// Immagine di una foto (se c'è); se manca la si chiede al gruppo, al massimo ogni minuto.
    pub(super) fn photo_image(&mut self, hash: &str) -> Option<slint::Image> {
        if hash.is_empty() || !crate::photo::valid_hash(hash) {
            return None;
        }
        if let Some(img) = self.photos.get(hash) {
            return Some(img.clone());
        }
        match crate::photo::load(&self.store.base, hash).and_then(|b| crate::photo::to_image(&b)) {
            Some(img) => {
                if self.photos.len() >= 64 {
                    self.photos.clear();
                }
                self.photos.insert(hash.to_string(), img.clone());
                Some(img)
            }
            None => {
                let now = Self::now_secs();
                if self.group.is_some() && self.photo_asked.get(hash).is_none_or(|t| now - t >= 15) {
                    if self.photo_asked.len() >= 256 {
                        self.photo_asked.retain(|_, t| now - *t < 60);
                    }
                    // a chi l'ha annunciata (collegamento diretto se c'è), altrimenti a tutti;
                    // dalla seconda volta a tutti (chi l'aveva annunciata può essere offline)
                    let again = self.photo_asked.insert(hash.to_string(), now).is_some();
                    let to = if again { None } else { self.photo_src.get(hash).cloned() };
                    let msg = prep_core::group::GroupMsg::PhotoGet { hash: hash.to_string() };
                    self.with_engine(Sess::Group, move |e, _| vec![e.group_msg_to(to.as_deref(), msg)]);
                }
                None
            }
        }
    }

    /// Avvisa un membro (o tutti, con `to` vuoto) di venire a studiare. Arriva subito a chi è
    /// collegato; gli altri lo ricevono quando aprono l'app (entro 48 ore).
    pub(super) fn group_ping(&mut self, to: &str) {
        let now = Self::now_secs();
        let key = if to.is_empty() { "*".to_string() } else { to.to_string() };
        if self.ping_sent.get(&key).is_some_and(|t| now - t < 60) {
            self.toast("Avviso già mandato: riprova tra un minuto");
            return;
        }
        if self.group.is_none() {
            self.toast("Nessun gruppo collegato");
            return;
        }
        self.ping_sent.insert(key, now);
        let msg = prep_core::group::GroupMsg::Ping {
            id: p2p::random_id(),
            from: self.user_id(),
            name: self.display_name(),
            to: to.to_string(),
            at: now,
            pit: self.shown_state() == prep_core::group::State::Pause,
        };
        self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(msg, true)]);
        let who = if to.is_empty() {
            "a tutto il gruppo".to_string()
        } else {
            self.groups
                .active()
                .and_then(|g| g.members.get(to))
                .map(|m| format!("a {}", m.status.name))
                .unwrap_or_else(|| "al membro".to_string())
        };
        self.toast(format!("Avviso mandato {who}"));
    }

    /// Smette di seguire un altro: si torna alla propria macchina o, se non si è in pista, al
    /// circuito dall'alto.
    pub(super) fn cam_unfollow(&mut self) {
        self.cam_follow = None;
        self.cam_other = None;
        if !self.cam_me_on {
            self.race_view = Some((self.shown_state(), true));
        }
        self.refresh_group();
    }

    /// «Segui» / «Tutto il circuito»: la vista scelta a mano vale finché non inizia o finisce la
    /// sessione
    pub(super) fn race_view_toggle(&mut self) {
        let now = self.ui().global::<AppState>().get_race_overview();
        // seguendo un altro, «Tutto il circuito» smette di seguirlo
        if self.cam_follow.take().is_some() {
            self.race_view = Some((self.shown_state(), true));
            self.ui().global::<AppState>().set_race_overview(true);
            self.refresh_group();
            return;
        }
        self.race_view = Some((self.shown_state(), !now));
        if now {
            // «Segui»: la propria macchina, o un altro a caso se non si è in pista
            self.cam_other = None;
            self.px_fallback = false;
        }
        self.ui().global::<AppState>().set_race_overview(!now);
        self.refresh_group();
    }

    /// L'amministratore fissa il circuito (`-1` = uno diverso ogni giorno).
    pub(super) fn group_set_circuit(&mut self, c: i32) {
        if !self.can_admin_group() {
            self.toast("Solo l'amministratore sceglie il circuito");
            return;
        }
        self.claim_legacy_admin();
        let now = Self::now_secs();
        let Some(g) = self.groups.active_mut() else { return };
        g.circuit = (c >= 0).then_some(c as u32);
        g.info_at = now.max(g.info_at + 1);
        g.sign_current_info();
        let _ = self.groups.save(&self.store.base);
        self.circuit_shown = None;
        self.group_send_info();
        self.toast(if c >= 0 {
            format!("Circuito del gruppo: {}", prep_core::group::circuit_name(c as usize))
        } else {
            "Il circuito cambia ogni giorno".to_string()
        });
        self.refresh_group();
    }

    /// Rinomina il gruppo attivo: stesso codice, stessi membri e dati; il nuovo nome arriva a
    /// tutti con le impostazioni dell'amministratore. Nei gruppi senza amministratore noto
    /// (creati con versioni precedenti) chi rinomina per primo lo diventa.
    pub(super) fn group_rename(&mut self, name: &str) {
        let name: String = name.trim().chars().take(60).collect();
        if name.is_empty() {
            self.toast("Scrivi il nuovo nome del gruppo");
            return;
        }
        let me = self.user_id();
        let now = Self::now_secs();
        if !self.can_admin_group() {
            self.toast("Solo l'amministratore può rinominare il gruppo");
            return;
        }
        self.claim_legacy_admin();
        let _ = me;
        let Some(g) = self.groups.active_mut() else { return };
        g.name = name.clone();
        g.info_at = now.max(g.info_at + 1);
        g.sign_current_info();
        let _ = self.groups.save(&self.store.base);
        self.group_send_info();
        self.toast(format!("Gruppo rinominato in «{name}»"));
        self.refresh_group();
    }

    /// L'amministratore toglie un membro dal gruppo (prima si conferma).
    pub(super) fn group_kick(&mut self, uid: &str) {
        if !self.is_group_admin() {
            self.toast("Solo l'amministratore del gruppo può rimuovere i membri");
            return;
        }
        let name =
            self.groups.active().and_then(|g| g.members.get(uid)).map(|m| m.status.name.clone()).unwrap_or_default();
        self.open_dialog(
            Dialog::Kick(uid.to_string()),
            &format!("Rimuovere {name} dal gruppo?"),
            "Potrà solo chiedere di rientrare.",
            "Rimuovi",
        );
    }

    pub(super) fn group_kick_now(&mut self, uid: &str) {
        let now = Self::now_secs();
        let me = self.user_id();
        let was_open = !self.group_closed();
        // chiave nuova per chi resta (un gruppo ancora aperto diventa su approvazione: chi è
        // tolto potrà chiedere di rientrare)
        let keys = self.groups.active_mut().and_then(|g| g.kick(&me, uid, now));
        let _ = self.groups.save(&self.store.base);
        self.group_send_info();
        self.group_send_info_stored();
        if let Some(k) = keys {
            self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(k, true)]);
        }
        self.ui().global::<AppState>().set_member_sel(ss(""));
        self.toast(if was_open { "Membro rimosso: ora si entra su approvazione" } else { "Membro rimosso" });
        self.refresh_group();
    }

    /// Fa scegliere una foto: profilo («user») o del gruppo («group», solo l'amministratore).
    pub(super) fn pick_photo(&mut self, kind: &str) {
        if kind == "group" && !self.can_admin_group() {
            self.toast("Solo l'amministratore può cambiare la foto del gruppo");
            return;
        }
        #[cfg(target_os = "android")]
        if let Err(e) = crate::android_pick_photo(kind) {
            self.toast(format!("Selettore immagini non disponibile: {e}"));
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::pick_photo(self.store.base.join("import"), if kind == "group" { "group" } else { "user" });
        // computer (anche Flatpak): finestra di sistema, fuori dal thread dell'interfaccia
        #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
        {
            let kind = kind.to_string();
            let title = if kind == "group" { "Scegli la foto del gruppo" } else { "Scegli la foto profilo" };
            spawn_background(move || {
                let Some(p) = crate::desktop_files::pick_file_titled(title) else { return };
                let res = std::fs::read(&p);
                let _ = slint::invoke_from_event_loop(move || {
                    with_ctrl(|c| match res {
                        Ok(bytes) => c.photo_imported(&kind, &bytes),
                        Err(e) => c.toast(format!("Errore: {e}")),
                    })
                });
            });
        }
    }

    /// Immagine scelta: si apre il ritaglio (quadrato, spostabile e ingrandibile).
    pub(super) fn photo_imported(&mut self, kind: &str, bytes: &[u8]) {
        let img = match crate::photo::decode(bytes) {
            Ok(i) => i,
            Err(e) => {
                self.toast(e);
                return;
            }
        };
        let rgba = img.to_rgba8();
        let (w, h) = (rgba.width(), rgba.height());
        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(rgba.as_raw(), w, h);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_crop_img(slint::Image::from_rgba8(buf));
        st.set_crop_w(w as f32);
        st.set_crop_h(h as f32);
        st.set_crop_title(ss(if kind == "group" { "Foto del gruppo" } else { "Foto profilo" }));
        st.set_crop_visible(true);
        self.crop = Some((kind.to_string(), img));
    }

    /// «Usa foto»: il quadrato scelto (in pixel dell'immagine) diventa la foto.
    pub(super) fn crop_done(&mut self, x: f32, y: f32, side: f32) {
        self.ui().global::<AppState>().set_crop_visible(false);
        let Some((kind, img)) = self.crop.take() else { return };
        match crate::photo::crop_encode(&img, x, y, side) {
            Ok(jpeg) => self.photo_save(&kind, jpeg),
            Err(e) => self.toast(e),
        }
    }

    pub(super) fn crop_cancel(&mut self) {
        self.ui().global::<AppState>().set_crop_visible(false);
        self.crop = None;
    }

    /// Foto pronta: salvata e annunciata al gruppo e ai propri dispositivi.
    fn photo_save(&mut self, kind: &str, jpeg: Vec<u8>) {
        let hash = match crate::photo::save(&self.store.base, &jpeg) {
            Ok(h) => h,
            Err(e) => {
                self.toast(format!("Errore: {e}"));
                return;
            }
        };
        if kind == "group" {
            if !self.can_admin_group() {
                return;
            }
            self.claim_legacy_admin();
            let now = Self::now_secs();
            if let Some(g) = self.groups.active_mut() {
                g.photo = hash.clone();
                g.info_at = now.max(g.info_at + 1);
                g.sign_current_info();
            }
            let _ = self.groups.save(&self.store.base);
            self.group_send_info();
            self.toast("Foto del gruppo aggiornata");
        } else {
            let mut s = self.store.settings();
            s.photo = hash.clone();
            let _ = self.store.save_settings(&s);
            self.profile_changed();
            self.group_send();
            self.toast("Foto profilo aggiornata");
        }
        // gli altri vedono il nuovo hash nello stato (o nelle impostazioni del gruppo) e la
        // chiedono subito, sul collegamento diretto quando c'è
        let _ = jpeg;
        self.refresh_profile_photo();
        self.refresh_group();
    }

    pub(super) fn remove_photo(&mut self, kind: &str) {
        if kind == "group" {
            if !self.is_group_admin() {
                return;
            }
            let now = Self::now_secs();
            if let Some(g) = self.groups.active_mut() {
                g.photo.clear();
                g.info_at = now.max(g.info_at + 1);
                g.sign_current_info();
            }
            let _ = self.groups.save(&self.store.base);
            self.group_send_info();
        } else {
            let mut s = self.store.settings();
            s.photo.clear();
            let _ = self.store.save_settings(&s);
            self.profile_changed();
            self.group_send();
        }
        self.refresh_profile_photo();
        self.refresh_group();
    }

    pub(super) fn refresh_profile_photo(&mut self) {
        let hash = self.store.settings().photo;
        let img = self.photo_image(&hash);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_my_has_photo(img.is_some());
        st.set_my_photo(img.unwrap_or_default());
        st.set_my_initial(ss(self
            .display_name()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()));
    }

    /// Il mio stato nel gruppo: questo dispositivo più gli altri miei (stesso id utente), con la
    /// mappa di calore.
    pub(super) fn my_combined_status(&mut self, now: i64, ck: &prep_core::group::Clock) -> prep_core::group::Status {
        use prep_core::group::State;
        let ck = *ck;
        let me_dev = self.device_id();
        let me_id = self.user_id();
        let here = self.my_group_status(now, true);
        let mut devs = vec![(here.clone(), true)];
        let mut seen = vec![me_dev.clone()];
        if let Some(m) = self.groups.active().and_then(|g| g.members.get(&me_id)) {
            for (d, ds) in &m.devices {
                if *d != me_dev {
                    devs.push(prep_core::group::frozen(&ds.local(), ds.last_seen, &ck));
                    seen.push(d.clone());
                }
            }
        }
        // altri propri dispositivi non visti nel gruppo: il loro ultimo stato (contato in
        // diretta, arriva ogni 10 s dalla sincronizzazione) o, se tace da un pezzo, il registro
        let mut others: Vec<&String> = self.study_log.others.keys().chain(self.own_devs.keys()).collect();
        others.sort();
        others.dedup();
        for d in others {
            if seen.contains(d) {
                continue;
            }
            match self.own_devs.get(d) {
                Some((s, at)) if now - at < 120 => devs.push(prep_core::group::frozen(s, *at, &ck)),
                _ => {
                    if let Some(l) = self.study_log.others.get(d) {
                        let log: prep_core::group::StudyLog = l.clone().into();
                        let idle = prep_core::score::Score::ONE;
                        let s = prep_core::group::my_status("", 0, State::Idle, &log, None, &ck, false, idle);
                        devs.push((s, false));
                    }
                }
            }
        }
        let (mut c, _) = prep_core::group::combine(&devs, &ck);
        // nome e attività sono quelli di questo dispositivo; il colore è di quello che ha
        // aperto la sessione in corso (questo, se studia qui)
        c.name = here.name;
        if self.shown_state() != State::Idle || c.state == State::Idle {
            c.color = here.color;
            c.skin = here.skin.clone();
            c.abiti = here.abiti.clone();
        }
        c.photo = here.photo;
        if self.shown_state() != State::Idle {
            c.state = self.shown_state();
            c.pit_since = here.pit_since;
            c.doing = here.doing;
        }
        c
    }

    pub(super) fn refresh_group(&mut self) {
        use prep_core::group::{fmt_secs, live, standings, Period, State};
        use prep_core::score::LAP_PTS;
        // un solo istante per secondi e millesimi: letti in due momenti, al cambio di secondo la
        // posizione delle monoposto risultava indietro di un secondo e poi scattava in avanti
        let now_ms = Utc::now().timestamp_millis();
        let at = Instant::now();
        let now = now_ms.div_euclid(1000);
        // senza gruppo la notifica non ha la riga della gara
        self.notify_race.clear();
        let ck = prep_core::group::Clock::local(now);
        let today = ck.today;
        let me_dev = self.device_id();
        let me_id = self.user_id();
        // io: questo dispositivo più gli altri miei (stesso id utente) visti nel gruppo
        let mine = self.my_combined_status(now, &ck);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let (t, _, _, _) = live(&mine, &ck);
        let my_pts = prep_core::group::live_pts(&mine, &ck);
        let laps = (my_pts[0] / LAP_PTS) as u64;
        if laps > self.my_laps && self.shown_state() == State::Studying && self.my_laps > 0 {
            if laps.is_multiple_of(10) {
                self.toast(format!("{laps} giri: {} di studio oggi!", fmt_secs(t)));
            }
            st.set_lap_flash(st.get_lap_flash() + 1);
        }
        self.my_laps = laps;
        st.set_study_elsewhere(self.twin_stoppable(now).is_some());
        st.set_study_state(match self.shown_state() {
            State::Idle => 0,
            State::Studying => 1,
            State::Pause => 2,
        });
        self.sday_mostra(now);
        let sc = self.score_now(now);
        st.set_study_today(ss(if self.shown_state() == State::Studying {
            format!("Oggi {} · {} punti · ×{}", fmt_secs(t), fmt_pts(my_pts[0]), fmt_mult(sc.mult))
        } else {
            format!("Oggi {} · {} punti", fmt_secs(t), fmt_pts(my_pts[0]))
        }));
        st.set_study_short(ss(format!("{} oggi", fmt_secs(t))));
        st.set_study_lap((my_pts[0] % LAP_PTS / LAP_PTS) as f32);
        // card della gara: tempo grande, punti e moltiplicatore sul tabellone della scena
        st.set_race_time(ss(fmt_secs(t)));
        st.set_race_pts(ss(format!("{} punti", fmt_pts(my_pts[0]))));
        st.set_race_mult(ss(if self.shown_state() == State::Studying && sc.mult >= 1.05 {
            format!("×{}", fmt_mult(sc.mult)).replace(",0", "")
        } else {
            String::new()
        }));
        if let Some(m) = sync_model(
            st.get_groups(),
            self.groups
                .groups
                .iter()
                .map(|g| GroupVM { id: ss(&g.code), name: ss(&g.name), active: g.code == self.groups.active })
                .collect::<Vec<_>>(),
        ) {
            st.set_groups(m);
        }
        let solo = prep_core::group::Group::default();
        let has = self.groups.active().is_some();
        let g = self.groups.active().unwrap_or(&solo);
        st.set_group_has(has);
        if !has {
            if let Some(m) = sync_model(st.get_ranking(), Vec::<RankVM>::new()) {
                st.set_ranking(m);
            }
            st.set_home_race_title(ss(""));
            st.set_home_race_sub(ss(""));
        }
        st.set_group_has(true);
        st.set_group_name(ss(&g.name));
        st.set_group_id(ss(&g.code));
        let group_admin = g.admin.clone();
        let group_can_admin = g.can_admin(&me_id);
        let group_photo = g.photo.clone();
        let group_code = g.code.clone();
        // membri: io (sempre) e gli altri visti, ognuno con i suoi dispositivi sommati;
        // (id utente, stato, collegato, ultima volta visto)
        let mut all: Vec<(String, prep_core::group::Status, bool, i64)> = Vec::new();
        for (id, m) in &g.members {
            if *id != me_id && *id != me_dev && !g.removed.contains(id) {
                let (c, on) = prep_core::group::combine(&m.device_list(&ck), &ck);
                all.push((id.clone(), c, on, m.last_seen));
            }
        }
        // ordine stabile (la propria macchina per ultima, sopra le altre)
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all.push((me_id.clone(), mine.clone(), true, now));
        let on_track = all.iter().filter(|(_, s, on, _)| *on && s.state == State::Studying).count();
        // scia di gruppo: gli altri in pista adesso
        self.racing_others =
            all.iter().filter(|(id, s, on, _)| *id != me_id && *on && s.state == State::Studying).count();
        // circuito del giorno (o quello fissato dall'amministratore)
        let ci = prep_core::group::circuit_today(&g.code, g.circuit, Utc::now().timestamp().div_euclid(86_400));
        st.set_circuit_fixed(g.circuit.map(|c| c as i32).unwrap_or(-1));
        let circuit = prep_core::group::circuit(ci);
        if self.circuit_shown != Some(ci) {
            self.circuit_shown = Some(ci);
            st.set_track_cmd(ss(&circuit.commands));
            st.set_track_aspect(circuit.aspect as f32);
        }
        st.set_track_scale(prep_core::group::circuit_scale(all.len()) as f32);
        let mut lane_i = 0usize;
        let mut cars: Vec<CarVM> = Vec::new();
        // (nome, posizione, velocità, io, in gara): per «X m davanti» in concentrazione
        let mut racers: Vec<(String, f32, f32, bool, bool)> = Vec::new();
        let frac = now_ms.rem_euclid(1000) as f64 / 1000.0;
        let now_f = now_ms as f64 / 1000.0;
        self.car_track.retain(|k, _| all.iter().any(|(id, _, _, _)| id == k));
        let empty_crew: ModelRc<CrewVM> = ModelRc::default();
        // soste finite: via dalla cache
        let pitting: BTreeSet<(String, i64)> = all
            .iter()
            .filter(|(_, s, on, _)| *on && s.state == State::Pause)
            .map(|(id, s, _, _)| (id.clone(), s.pit_since))
            .collect();
        self.crews.retain(|k, _| pitting.contains(k));
        for (id, s, on, _) in all.iter() {
            let me = *id == me_id;
            let racing = *on && s.state == State::Studying;
            let pit = *on && s.state == State::Pause;
            let parked = !racing && !pit;
            // corsie: la propria al centro, le altre alternate ai lati
            let side = 1.0;
            let lane = if pit {
                0.0
            } else if racing && !me {
                lane_i += 1;
                [-1.0, 1.0][(lane_i - 1) % 2]
            } else {
                0.0
            };
            let initial = s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            // la stessa squadra per tutta la sosta (stesso modello: niente ripartenze)
            let crew = if pit {
                let key = (id.clone(), s.pit_since);
                self.crews
                    .entry(key)
                    .or_insert_with(|| {
                        let seed = p2p::sha256_hex(format!("{id}/{}", s.pit_since).as_bytes());
                        let seed = u64::from_str_radix(&seed[..16], 16).unwrap_or(1);
                        model(
                            prep_core::group::pit_crew(seed)
                                .into_iter()
                                .map(|m| CrewVM {
                                    x: m.x as f32,
                                    y: m.y as f32,
                                    rot: m.rot as f32,
                                    tool: m.tool,
                                    tire: m.tire,
                                    sign: m.sign,
                                    alt: m.alt,
                                })
                                .collect(),
                        )
                    })
                    .clone()
            } else {
                empty_crew.clone()
            };
            // posizione con le frazioni di secondo: in pista avanza in modo continuo
            // posizione = punti di oggi (un giro ogni LAP_PTS), velocità = moltiplicatore
            let m = if s.mult > 0.0 { s.mult as f64 } else { 1.0 };
            let secs = prep_core::group::live_pts(s, &ck)[0] + if racing { frac * m } else { 0.0 };
            let (f, v) = self.smooth_car(id, secs / LAP_PTS, if racing { m / LAP_PTS } else { 0.0 }, racing, now_f);
            if race_log() {
                // prove a più istanze: punti stimati, posizione e velocità mostrate (in punti)
                let who: String = s.name.split_whitespace().collect::<Vec<_>>().join("_");
                eprintln!(
                    "RACE {now_ms} {who} {} {:?} {secs:.3} {:.3} {:.4} {m:.3}",
                    u8::from(me),
                    s.state,
                    f * LAP_PTS,
                    v * LAP_PTS
                );
            }
            // foto profilo: cerchi del paddock e cartellini della gara a pixel
            let photo = if !s.photo.is_empty() { self.photo_image(&s.photo.clone()) } else { None };
            cars.push(CarVM {
                name: ss(s.name.split_whitespace().next().unwrap_or_default()),
                has_photo: photo.is_some(),
                photo: photo.unwrap_or_default(),
                initial: ss(s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()),
                chute: s.chute_until > now,
                zap: s.short_until > now,
                id: ss(id),
                skin: ss(&s.skin),
                abiti: ss(&s.abiti),
                spr: self.map_sprites(&s.skin, s.color, abiti_v(&s.abiti)),
                crew,
                f: f as f32,
                v: v as f32,
                side: side as f32,
                stack: 0.0,
                run: 0.0,
                color: slint::Color::from_argb_encoded(s.color),
                label: ss(initial),
                me,
                racing,
                pit,
                parked,
                offline: !*on,
                lane: lane as f32,
                fx: if racing { s.fx as i32 } else { 0 },
                others: 0,
                plan: if racing { s.plan } else { 0.0 },
                mult: if racing { m as f32 } else { 1.0 },
                level: s.level,
            });
            if let Some(c) = cars.last() {
                racers.push((s.name.clone(), c.f, c.v, c.me, c.racing));
            }
        }
        // effetti calcolati qui: compagni in pista (raffiche), primo in classifica (scia d'oro),
        // sorpasso (±1 sulla propria macchina), record personale del giorno
        let in_race = cars.iter().filter(|c| c.racing).count();
        for c in cars.iter_mut().filter(|c| c.racing) {
            c.others = (in_race as i32 - 1).clamp(0, 3);
        }
        if cars.iter().filter(|c| c.f > 0.0).count() >= 2 {
            let lead = cars
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.parked)
                .max_by(|a, b| a.1.f.total_cmp(&b.1.f))
                .map(|(i, _)| i);
            if let Some(c) = lead.and_then(|i| cars.get_mut(i)).filter(|c| c.racing) {
                c.fx |= 256;
            }
        }
        let now_ms = Utc::now().timestamp_millis();
        if let Some(my_f) = cars.iter().find(|c| c.me && c.racing).map(|c| c.f) {
            let rank = cars.iter().filter(|c| !c.me && (c.racing || c.pit) && c.f > my_f).count();
            if let Some(prev) = self.last_rank {
                if rank != prev {
                    self.pass_sign = if rank < prev { 1 } else { -1 };
                    self.pass_until = now_ms + 1600;
                }
            }
            self.last_rank = Some(rank);
            // record: oggi più punti del miglior giorno precedente (una volta al giorno)
            let log = self.study_log.combined();
            let today_key = ck.today.format("%Y-%m-%d").to_string();
            let best = log.pts.iter().filter(|(d, _)| **d != today_key).map(|(_, v)| *v).fold(0.0, f64::max);
            if best > 0.0 && my_pts[0] > best && self.pb_day != Some(ck.today) {
                self.pb_day = Some(ck.today);
                self.pb_until = now_ms + 2400;
            }
        } else {
            self.last_rank = None;
        }
        if let Some(me) = cars.iter_mut().find(|c| c.me) {
            if self.pass_until > now_ms {
                me.fx |= if self.pass_sign > 0 { 512 } else { 1024 };
            }
            if self.pb_until > now_ms && me.racing {
                me.fx |= prep_core::score::FX_PB as i32;
            }
        }
        // modalità dimostrativa degli effetti: altre monoposto attorno alla propria
        if self.fx_demo {
            fx_showcase(&mut cars, self.fx_stage);
        }
        // con qualcuno in pista la gara si vede da vicino, se non si è scelto il circuito; senza
        // nessuno c'è solo il circuito dall'alto
        // (ai box la telecamera resta sul proprio mezzo, o su quello che si è scelto di seguire)
        let seguibile =
            |c: &CarVM, scelto: Option<&str>| c.racing || (c.pit && (c.me || scelto == Some(c.id.as_str())));
        let live_race = cars.iter().any(|c| seguibile(c, self.cam_follow.as_deref()));
        let overview = !live_race
            || match self.race_view {
                // (pista e box sono la stessa sessione: la scelta resta)
                Some((s, v)) if (s == State::Idle) == (self.shown_state() == State::Idle) => v,
                _ => self.px_fallback,
            };
        st.set_race_overview(overview);
        // pit stop: i 10 minuti per rientrare con le gomme nuove
        let (pit_frac, pit_left) = match (self.shown_state(), self.pit_since) {
            (State::Pause, Some(t)) => {
                let left = (600 - (Utc::now().timestamp() - t)).max(0);
                (left as f32 / 600.0, format!("{}:{:02}", left / 60, left % 60))
            }
            _ => (0.0, String::new()),
        };
        st.set_pit_frac(pit_frac);
        st.set_pit_left(ss(&pit_left));
        let my_m = if self.shown_state() == State::Studying { sc.mult } else { 1.0 };
        let my_secs = my_pts[0] + if self.shown_state() == State::Studying { frac * my_m } else { 0.0 };
        st.set_cam_f((my_secs / LAP_PTS) as f32);
        st.set_lap_speed((my_m / LAP_PTS) as f32);
        st.set_cam_speed(if self.shown_state() == State::Studying { (my_m / LAP_PTS) as f32 } else { 0.0 });
        // piazzole dei pit stop: fuori dalla strada e senza sovrapporsi, anche quando più
        // macchine vanno in pausa nello stesso punto (calcolo ricordato finché le soste non
        // cambiano)
        let stops: Vec<f64> = cars.iter().filter(|c| c.pit).map(|c| c.f as f64).collect();
        if !stops.is_empty() {
            let key = (ci, all.len(), stops.iter().map(|f| (f * 10000.0) as i64).collect::<Vec<_>>());
            if self.pit_cache.as_ref().is_none_or(|(k, _)| *k != key) {
                self.pit_cache = Some((key, prep_core::group::pit_places(ci, all.len(), &stops)));
            }
            if let Some((_, places)) = &self.pit_cache {
                for (c, (side, level)) in cars.iter_mut().filter(|c| c.pit).zip(places) {
                    c.side = *side as f32;
                    c.stack = *level as f32;
                    c.run = prep_core::group::pit_run(ci, all.len(), *level) as f32;
                }
            }
        }
        // chi segue la telecamera: chi si è scelto («Segui» sulla sua scheda), se no la propria
        // macchina (anche se si studia da un altro proprio dispositivo), se no uno a caso tra chi è
        // in pista. Entrando in pista si torna sulla propria. La telecamera usa la stessa velocità
        // della macchina (niente scatti tra un aggiornamento e l'altro)
        let me_on = cars.iter().any(|c| c.me && (c.racing || c.pit));
        if me_on && !self.cam_me_on {
            self.cam_follow = None;
        }
        self.cam_me_on = me_on;
        let racing: Vec<(&str, bool)> =
            cars.iter().filter(|c| seguibile(c, self.cam_follow.as_deref())).map(|c| (c.id.as_str(), c.me)).collect();
        self.cam_follow.take_if(|f| !racing.iter().any(|(id, _)| *id == f.as_str()));
        let cam = prep_core::group::camera_car(
            self.cam_follow.as_deref(),
            self.cam_other.as_deref(),
            &racing,
            now_ms.unsigned_abs(),
        );
        let target = cam.and_then(|id| cars.iter().find(|c| c.id.as_str() == id)).cloned();
        self.cam_other = target.as_ref().filter(|c| !c.me).map(|c| c.id.to_string());
        if self.cam_follow.is_some() {
            st.set_race_overview(false);
        }
        // la propria, studiando qui, ha già la posizione più fresca (sopra)
        if let Some(c) = target.filter(|c| !c.me || self.shown_state() != State::Studying) {
            st.set_cam_f(c.f);
            st.set_cam_speed(c.v.max(0.0));
        }
        // etichetta sul circuito: chi stai seguendo (con la ✕ per smettere)
        let (fname, fcolor) = self
            .cam_other
            .as_deref()
            .and_then(|fid| all.iter().find(|(id, _, _, _)| id.as_str() == fid))
            .map(|(_, s, _, _)| (s.name.clone(), slint::Color::from_argb_encoded(s.color)))
            .or_else(|| {
                let fid = self.cam_other.as_deref()?;
                let c = cars.iter().find(|c| c.id.as_str() == fid)?;
                Some((c.name.to_string(), c.color))
            })
            .unwrap_or_default();
        st.set_cam_follow_name(ss(fname));
        st.set_cam_follow_id(ss(self.cam_other.as_deref().unwrap_or_default()));
        st.set_cam_follow_color(fcolor);
        // mappe di calore: la propria e quella del membro toccato in classifica
        let all_log = self.study_log.combined();
        let my_hist = mine.hist.as_ref().map(|h| h.on(today)).unwrap_or_else(|| all_log.hist(today));
        // la propria: anche oltre le 12 settimane condivise, dal registro locale (fino a un anno)
        let my_long: Vec<u32> = (0..366)
            .map(|i| {
                let d = (today - chrono::Duration::days(i)).format("%Y-%m-%d").to_string();
                let local = all_log.days.get(&d).copied().unwrap_or(0) as u32;
                local.max(my_hist.get(i as usize).copied().unwrap_or(0))
            })
            .collect();
        let hm = heat_month(&my_long, today, self.heat_back[0]);
        let gsel = self.gcal_sel.unwrap_or(-1);
        let label_of =
            |cells: &[crate::HeatVM]| cells.iter().find(|c| c.idx as i64 == gsel).map(|c| c.label.to_string());
        let my_label = label_of(&hm.cells).unwrap_or_default();
        if let Some(m) = sync_model(st.get_my_heat(), hm.cells) {
            st.set_my_heat(m);
        }
        st.set_my_heat_total(ss(hm.total));
        st.set_my_heat_title(ss(hm.title));
        st.set_my_heat_prev(hm.can_prev);
        st.set_my_heat_next(self.heat_back[0] > 0);
        // calendario: «Tu», gli altri membri (in ordine di nome), «Gruppo»
        let mut people: Vec<(String, String)> =
            all.iter().filter(|(id, _, _, _)| *id != me_id).map(|(id, s, _, _)| (id.clone(), s.name.clone())).collect();
        people.sort_by_key(|p| p.1.to_lowercase());
        let mut labels = vec![ss("Tu")];
        let mut ids = vec![ss("")];
        for (id, name) in &people {
            labels.push(ss(name));
            ids.push(ss(id));
        }
        labels.push(ss("Gruppo"));
        ids.push(ss("*"));
        if !self.cal_sel.is_empty() && !ids.iter().any(|i| i.as_str() == self.cal_sel) {
            self.cal_sel.clear();
        }
        let idx = ids.iter().position(|i| i.as_str() == self.cal_sel).unwrap_or(0);
        if let Some(m) = sync_model(st.get_cal_labels(), labels) {
            st.set_cal_labels(m);
        }
        if let Some(m) = sync_model(st.get_cal_ids(), ids) {
            st.set_cal_ids(m);
        }
        st.set_cal_index(idx as i32);
        let sel = if self.cal_sel == "*" { String::new() } else { self.cal_sel.clone() };
        if sel != self.heat_member {
            self.heat_member = sel.clone();
            self.heat_back[1] = 0;
        }
        let member_hist = all.iter().find(|(id, _, _, _)| *id == sel).and_then(|(_, s, _, _)| s.hist.as_ref());
        let mut member_label = String::new();
        match member_hist {
            Some(h) => {
                let hm = heat_month(&h.on(today), today, self.heat_back[1]);
                member_label = label_of(&hm.cells).unwrap_or_default();
                if let Some(m) = sync_model(st.get_member_heat(), hm.cells) {
                    st.set_member_heat(m);
                }
                st.set_member_heat_title(ss(hm.title));
                st.set_member_heat_prev(hm.can_prev);
            }
            None => {
                if let Some(m) = sync_model(st.get_member_heat(), Vec::new()) {
                    st.set_member_heat(m);
                }
            }
        }
        st.set_member_heat_next(self.heat_back[1] > 0);
        st.set_cal_day_label(ss(if sel.is_empty() { my_label } else { member_label }));
        st.set_gcal_sel(gsel as i32);
        self.refresh_group_calendar(&all, today, &ck, &me_id);
        self.refresh_profile(&all, &ck);
        let p = self.group_period;
        let refs: Vec<(&str, &prep_core::group::Status)> = all.iter().map(|(i, s, _, _)| (i.as_str(), s)).collect();
        let order = standings(refs.into_iter(), &ck, p);
        let order: Vec<(String, prep_core::group::Status)> =
            order.into_iter().map(|(i, s)| (i.to_string(), s.clone())).collect();
        let photos: Vec<Option<slint::Image>> = order
            .iter()
            .map(|(_, s)| s.photo.clone())
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| self.photo_image(&h))
            .collect();
        // per Oggi: posizione in gara e distacco da chi precede
        {
            let pts: Vec<f64> = order.iter().map(|(_, s)| prep_core::group::points(s, &ck, p)).collect();
            if let Some(i) = order.iter().position(|(id, _)| *id == me_id) {
                st.set_home_race_title(ss(format!("{}° in gara", i + 1)));
                st.set_home_race_sub(ss(if i == 0 {
                    if order.len() > 1 {
                        "sei in testa".to_string()
                    } else {
                        "sei solo in gara".to_string()
                    }
                } else {
                    let who = order[i - 1].1.name.split_whitespace().next().unwrap_or("").to_string();
                    format!("{} punti da {who}", fmt_pts((pts[i - 1] - pts[i]).max(0.0)))
                }));
            }
        }
        let thumbs: Vec<slint::Image> =
            order.iter().map(|(_, s)| self.skin_thumb(&s.skin, s.color, abiti_v(&s.abiti))).collect();
        let ranking: Vec<RankVM> = order
            .iter()
            .zip(photos)
            .zip(thumbs)
            .enumerate()
            .map(|(i, (((id, s), photo), car))| {
                let v = prep_core::group::points(s, &ck, p);
                let secs = prep_core::group::value(s, &ck, p);
                let on = all.iter().find(|(x, _, _, _)| x == id).is_some_and(|(_, _, o, _)| *o);
                RankVM {
                    car,
                    pos: i as i32 + 1,
                    id: ss(id),
                    has_photo: photo.is_some(),
                    photo: photo.unwrap_or_default(),
                    initial: ss(s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()),
                    admin: *id == group_admin,
                    name: ss(if *id == me_id { format!("{} (tu)", s.name) } else { s.name.clone() }),
                    color: slint::Color::from_argb_encoded(s.color),
                    value: ss(format!("{} pt", fmt_pts(v))),
                    laps: (prep_core::group::live_pts(s, &ck)[0] / LAP_PTS) as i32,
                    time: ss(fmt_secs(secs)),
                    status: ss(match (on, s.state) {
                        (false, _) => "non collegato",
                        (true, State::Studying) => "in pista",
                        (true, State::Pause) => "pit stop",
                        (true, State::Idle) => "al paddock",
                    }),
                    me: *id == me_id,
                    racing: on && s.state == State::Studying,
                    boost: ss(cars
                        .iter()
                        .find(|c| c.id.as_str() == id.as_str())
                        .filter(|c| (c.mult - 1.0).abs() > 0.04)
                        .map(|c| format!("×{}", fmt_mult(c.mult)))
                        .unwrap_or_default()),
                    zap: s.short_until > now,
                    malus: ss(malus_label(s, now)),
                }
            })
            .collect();
        let my_pos = order.iter().position(|(id, _)| *id == me_id).map(|i| i + 1).unwrap_or(1);
        // intestazione del gruppo: codice, amministratore, foto
        let gphoto = self.photo_image(&group_photo);
        st.set_group_has_photo(gphoto.is_some());
        st.set_group_photo(gphoto.unwrap_or_default());
        st.set_group_admin(group_can_admin);
        st.set_group_can_rename(group_can_admin);
        st.set_group_admin_name(ss(if group_admin.is_empty() {
            String::new()
        } else if group_admin == me_id {
            "tu".to_string()
        } else {
            all.iter().find(|(i, _, _, _)| *i == group_admin).map(|(_, s, _, _)| s.name.clone()).unwrap_or_default()
        }));
        st.set_group_code(ss(&group_code));
        // il codice a blocchi per il foglio «Invita» (si legge e si detta a pezzi)
        let parts: Vec<slint::SharedString> = group_code.split('-').filter(|p| !p.is_empty()).map(ss).collect();
        st.set_group_code_parts(model(parts));
        if group_code.is_empty() {
            st.set_inv_open(false);
        }
        // gruppo su approvazione: attesa (chi ha chiesto) e richieste (amministratore)
        {
            let g = self.groups.active();
            let closed = g.is_some_and(|g| g.closed());
            let waiting = g.is_some_and(|g| g.closed() && g.key.is_empty());
            st.set_grp_closed(closed);
            st.set_grp_waiting(waiting);
            if waiting {
                let since = g.map(|g| g.joined_at).unwrap_or(0);
                let mins = ((Self::now_secs() - since).max(0) / 60) as i32;
                let wait = match mins {
                    0 => "In attesa da meno di un minuto".to_string(),
                    1 => "In attesa da 1 minuto".to_string(),
                    m if m < 120 => format!("In attesa da {m} minuti"),
                    m => format!("In attesa da {} ore", m / 60),
                };
                // chi era stato tolto e ha chiesto di rientrare
                let was_removed = g.is_some_and(|g| g.removed.contains(&me_id));
                st.set_grp_waiting_sub(ss(if was_removed {
                    format!("{wait} · l'amministratore ti aveva tolto, deve riaccettarti")
                } else {
                    wait
                }));
            }
            let now = Self::now_secs();
            let reqs: Vec<JoinReqVM> = g
                .filter(|_| group_can_admin)
                .map(|g| {
                    g.requests
                        .iter()
                        .map(|r| {
                            let mins = (now - r.since).max(0) / 60;
                            let wait = if mins < 60 {
                                format!("aspetta da {mins} min")
                            } else {
                                format!("aspetta da {} ore", mins / 60)
                            };
                            let was = if g.removed.contains(&r.uid) {
                                " · era stato tolto"
                            } else if g.was_member(&r.uid) {
                                " · era già nel gruppo"
                            } else {
                                ""
                            };
                            JoinReqVM {
                                pk: ss(&r.pk),
                                name: ss(if r.name.is_empty() { "Senza nome" } else { &r.name }),
                                sub: ss(format!("{wait}{was}")),
                                initial: ss(r
                                    .name
                                    .chars()
                                    .next()
                                    .map(|c| c.to_uppercase().to_string())
                                    .unwrap_or("?".into())),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            st.set_grp_requests(model(reqs));
        }
        st.set_group_initial(ss(st
            .get_group_name()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()));
        // study day: la strada al posto del circuito
        let strada = self.sday_gara(my_pts[0], my_pos, all.len());
        self.notify_race = match &strada {
            Some((_, riga)) => riga.clone(),
            None => race_line(circuit.name, laps, my_pos, all.len()),
        };
        st.set_race_hud(ss(match self.shown_state() {
            State::Idle => format!("Circuito {}", circuit.name),
            State::Pause => format!("Pit stop · giro {} · {}° su {}", laps + 1, my_pos, all.len()),
            State::Studying => format!("Giro {} · {}° su {} · {}", laps + 1, my_pos, all.len(), fmt_secs(t)),
        }));
        st.set_race_live(live_race);
        // il mezzo di ieri: solo quando si è scesi in pista, mai di notte
        let ghost = Some(self.nudge())
            .filter(|n| n.on(prep_core::nudge::Voice::Ghost) && !prep_core::nudge::quiet(Local::now().time()))
            .filter(|_| self.study_state == State::Studying && !self.study_auto)
            .and_then(|_| self.study_log.ghost(now, &Local));
        st.set_race_ghost(ss(ghost.map_or(String::new(), |(p, _)| prep_core::nudge::ghost_line(my_pts[0], p))));
        self.ghost = ghost.map(|(p, v)| (p / LAP_PTS, v / LAP_PTS, Instant::now()));
        st.set_race_chip(ss(match self.shown_state() {
            State::Studying if strada.is_some() => strada.map(|s| s.0).unwrap_or_default(),
            _ if strada.is_some() => self.sday_oggi().map(|p| p.place.to_uppercase()).unwrap_or_default(),
            State::Idle => circuit.name.to_uppercase(),
            State::Pause => format!("PIT · GIRO {}", laps + 1),
            State::Studying => format!("P{} · GIRO {}", my_pos, laps + 1),
        }));
        let others_online = all.iter().filter(|(i, _, on, _)| *on && *i != me_id).count();
        let link = self.group.as_ref().map(|p| p.open.iter().any(|o| *o)).unwrap_or(false);
        // breve: sta su una riga sotto il nome del gruppo
        st.set_group_info(ss(format!(
            "{} {} · {} in pista{}",
            all.len(),
            if all.len() == 1 { "membro" } else { "membri" },
            on_track,
            if !link {
                " · si collega".to_string()
            } else if others_online == 0 {
                " · nessuno online".to_string()
            } else {
                format!(" · {others_online} online")
            }
        )));
        let _ = Period::Today;
        // aggiornamento riga per riga del modello persistente
        // «Insieme, entro domenica»: il totale e il proprio pezzo
        let goal = if self.nudge().level == prep_core::nudge::Level::Calm {
            None
        } else {
            prep_core::together::goal(all.iter().map(|(id, s, _, at)| (s, *id == me_id, *at)), today, now)
        }
        .unwrap_or_default();
        st.set_team_done(goal.done as i32);
        st.set_team_target(goal.target as i32);
        st.set_team_mine(goal.mine as i32);
        self.show_sprint(&all, &me_id, &ck);
        let n_cars = cars.len();
        // chi ti precede in pista e di quanto (un giro vale circa 2 km, solo per dare l'idea)
        let ahead = racers.iter().find(|r| r.3 && r.4).and_then(|me| {
            racers
                .iter()
                .filter(|r| !r.3 && r.4)
                .map(|r| ((r.1 - me.1).rem_euclid(1.0), r))
                .filter(|(gap, _)| *gap > 0.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(gap, r)| {
                    let m = (gap * 2000.0).round() as i32;
                    let trend = if r.2 < me.2 {
                        "la stai prendendo"
                    } else if r.2 > me.2 {
                        "si allontana"
                    } else {
                        "stesso passo"
                    };
                    let who = r.0.split_whitespace().next().unwrap_or("").to_string();
                    format!("{who} {m} m davanti · {trend}")
                })
        });
        st.set_ahead_text(ss(ahead.unwrap_or_default()));
        st.set_paddock_n(cars.iter().filter(|c| c.parked).count() as i32);
        if let Some(m) = sync_model(st.get_paddock_cars(), cars.iter().filter(|c| c.parked).cloned().collect()) {
            st.set_paddock_cars(m);
        }
        self.cars_at = Some(at);
        let m = &self.cars_model;
        for (i, c) in cars.into_iter().enumerate() {
            if i < m.row_count() {
                if m.row_data(i).as_ref() != Some(&c) {
                    m.set_row_data(i, c);
                }
            } else {
                m.push(c);
            }
        }
        while m.row_count() > n_cars {
            m.remove(m.row_count() - 1);
        }
        if let Some(m) = sync_model(st.get_ranking(), ranking) {
            st.set_ranking(m);
        }
    }

    /// Settimana dell'appello: conto alla rovescia e gara breve con chi prepara lo stesso esame.
    fn show_sprint(
        &mut self,
        all: &[(String, prep_core::group::Status, bool, i64)],
        me_id: &str,
        ck: &prep_core::group::Clock,
    ) {
        use prep_core::together::{sprint_pts, SPRINT};
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let n = self.nudge();
        let next = self.agenda.next_call(ck.today).and_then(|(_, e, c)| Some((e.name.clone(), c.date.parse().ok()?)));
        let next = next.filter(|_| n.level != prep_core::nudge::Level::Calm);
        let left = |d: &NaiveDate| (*d - ck.today).num_days();
        let Some((name, date)) = next.filter(|(_, d)| (0..=SPRINT).contains(&left(d))) else {
            st.set_sprint_name(ss(""));
            return;
        };
        let days = left(&date);
        let mine =
            all.iter().find(|(id, ..)| id == me_id).and_then(|(_, s, ..)| s.prof.as_ref()).map(|p| p.exam.clone());
        // la gara è una voce che si può spegnere; il conto alla rovescia resta
        let race = n.on(prep_core::nudge::Voice::Race);
        let mut rows: Vec<(String, bool, f64)> = all
            .iter()
            .filter(|(id, s, ..)| {
                id == me_id
                    || (race && s.prof.as_ref().is_some_and(|p| !p.exam.is_empty() && Some(&p.exam) == mine.as_ref()))
            })
            .map(|(id, s, ..)| {
                let pts = sprint_pts(s, prep_core::group::live_pts(s, ck)[0], ck.today, date);
                (s.name.split_whitespace().next().unwrap_or_default().to_string(), id == me_id, pts)
            })
            .collect();
        rows.sort_by(|a, b| b.2.total_cmp(&a.2));
        // chi è in testa e sé stessi: mai l'elenco di chi è indietro
        let my = rows.iter().position(|r| r.1).unwrap_or(0);
        let show: Vec<usize> = if my == 0 { vec![0, 1] } else { vec![my - 1, my] };
        let top = rows.first().map_or(1.0, |r| r.2).max(prep_core::score::LAP_PTS);
        let vm: Vec<SprintVM> = show
            .into_iter()
            .filter_map(|i| rows.get(i))
            .map(|(who, me, pts)| {
                let laps = (pts / prep_core::score::LAP_PTS) as i64;
                SprintVM {
                    name: ss(if *me { "Tu" } else { who }),
                    me: *me,
                    laps: ss(if laps == 1 { "1 giro".to_string() } else { format!("{laps} giri") }),
                    frac: (pts / top) as f32,
                }
            })
            .collect();
        let evening = n.is_evening(Local::now().time());
        st.set_sprint_line(ss(match days {
            0 => "In bocca al lupo.",
            1 if evening => "Basta così. Domani tocca a te.",
            1 => "Stasera si finisce.",
            _ => "",
        }));
        st.set_sprint_days(days as i32);
        if let Some(m) = sync_model(st.get_sprint_rows(), if days == 0 { vec![] } else { vm }) {
            st.set_sprint_rows(m);
        }
        st.set_sprint_name(ss(name));
    }

    pub(super) fn show_legal_if_needed(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_legal_text(ss(LEGAL_TEXT));
        let required = self.store.settings().legal_accepted < LEGAL_VERSION;
        st.set_legal_required(required);
        // all'apertura si mostrano dopo le premiazioni (vedi `intro_next`)
        if required && self.intro_done {
            st.set_legal_visible(true);
        }
    }

    pub(super) fn legal_accept(&mut self) {
        let mut s = self.store.settings();
        if s.legal_accepted < LEGAL_VERSION {
            s.legal_accepted = LEGAL_VERSION;
            let _ = self.store.save_settings(&s);
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_legal_required(false);
        st.set_legal_visible(false);
    }

    pub(super) fn save_username(&mut self, name: &str) {
        let mut s = self.store.settings();
        s.username = name.trim().chars().take(32).collect();
        s.legacy_uid.clear();
        match self.store.save_settings(&s) {
            Ok(()) => {
                self.ui().global::<AppState>().set_s_username(ss(&s.username));
                self.refresh_profile_photo();
            }
            Err(e) => self.toast(format!("Errore: {e}")),
        }
    }

    /// Invito ricevuto da link web (`#g=`) o intent Android: precompila il codice nella scheda
    /// Gruppo e chiede conferma esplicita prima di unirsi e condividere stato/profilo.
    pub(super) fn prompt_invite(&mut self, text: &str) {
        let Some((code, name, _)) = prep_core::group::parse_invite_full(text) else {
            self.toast("Invito non valido");
            return;
        };
        self.ui().global::<AppState>().set_group_join_text(ss(text.trim()));
        self.go_tab(2);
        let label = if name.trim().is_empty() {
            format!("Codice: {code}")
        } else {
            format!("Gruppo «{}» ({code})", name.trim())
        };
        let msg = format!(
            "{label}\n\nEntrando nel gruppo condividerai con i partecipanti il tuo nome, la foto profilo, il tempo di studio e la tua presenza online."
        );
        self.open_dialog(Dialog::JoinInvite(text.to_string()), "Entrare nel gruppo di studio?", &msg, "Entra");
    }

    pub(super) fn import_staged_file(&mut self, p: PathBuf) {
        // «Apri con» su Android consegna tutto come pacchetto: un file JSON singolo (uno
        // strumento condiviso, un file di quiz) va invece tra i file del pacchetto
        let head = vfs::read(&p).unwrap_or_default();
        // un backup completo: foglio di ripristino (niente si applica senza)
        if prep_core::backup::is_backup(&head) {
            self.restore_staged(p);
            return;
        }
        let single = !head.starts_with(&[0x1f, 0x8b])
            && head.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{')
            && prep_core::contents::classify("file.json", &head).is_ok_and(|k| k != prep_core::contents::Kind::Pack);
        if single {
            let to = p.with_file_name(format!("file-{}--file.json", chrono::Utc::now().timestamp_millis()));
            if vfs::rename(&p, &to).is_ok() {
                self.contents_import(to);
                return;
            }
        }
        self.import_pack_file(p, true);
    }

    pub(super) fn poll_import(&mut self) {
        if self.importing || self.dialog.is_some() || self.fsheet.is_some() {
            return;
        }
        let files = vfs::list_dir(&self.store.base.join("import"));
        // 0. pulsanti della notifica (`notifica-<ms>.action`): si cancellano subito (non vanno mai
        //    importati come contenuti) e vale solo l'ultimo, se recente
        let actions: Vec<_> = files.iter().filter(|p| p.extension().is_some_and(|x| x == "action")).cloned().collect();
        if !actions.is_empty() {
            let now_ms = Utc::now().timestamp_millis();
            let mut best: Option<(i64, String)> = None;
            for a in &actions {
                let verb = vfs::read_to_string(a).unwrap_or_default();
                let _ = vfs::remove_file(a);
                let at = a
                    .file_stem()
                    .and_then(|n| n.to_string_lossy().strip_prefix("notifica-").and_then(|t| t.parse::<i64>().ok()))
                    .unwrap_or(0);
                if (now_ms - at).abs() < 60_000 && best.as_ref().is_none_or(|b| at > b.0) {
                    best = Some((at, verb.trim().to_string()));
                }
            }
            if let Some((_, verb)) = best {
                self.notify_action(&verb);
            }
            return;
        }
        // 1. file singoli scelti esplicitamente in «Contenuti» o Strumenti PDF (`file-<ora>--<nome>`):
        //    vanno controllati PRIMA delle estensioni .photo/.invite per evitare dirottamenti
        if let Some(f) = files.iter().find(|p| {
            p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("file-"))
                && p.extension().is_none_or(|x| x != "tmp")
        }) {
            if self.pdf_pick.is_some() {
                self.pdf_file(f.clone());
            } else {
                self.contents_import(f.clone());
            }
            return;
        }
        // 2. foto scelte con il selettore (profilo o gruppo)
        if let Some(ph) = files.iter().find(|p| p.extension().is_some_and(|x| x == "photo")).cloned() {
            let bytes = vfs::read(&ph).unwrap_or_default();
            let _ = vfs::remove_file(&ph);
            let kind =
                if ph.file_name().is_some_and(|n| n.to_string_lossy().starts_with("group")) { "group" } else { "user" };
            if !bytes.is_empty() {
                self.photo_imported(kind, &bytes);
            }
            return;
        }
        // 3. inviti a un gruppo aperti con l'app (Android): chiedi conferma esplicita
        if let Some(inv) = files.iter().find(|p| p.extension().is_some_and(|x| x == "invite")) {
            let text = vfs::read_to_string(inv).unwrap_or_default();
            let _ = vfs::remove_file(inv);
            self.prompt_invite(&text);
            return;
        }
        // 4. file/pacchetti consegnati da altre app (prefisso `intent-`): richiedono conferma esplicita
        if let Some(ext) = files.iter().find(|p| {
            !vfs::is_dir(p)
                && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("intent-"))
                && p.extension().is_none_or(|x| x != "tmp")
        }) {
            let p = ext.clone();
            if vfs::read(&p).is_ok_and(|b| prep_core::backup::is_backup(&b)) {
                self.restore_staged(p);
                return;
            }
            let desc = vfs::read(&p)
                .ok()
                .and_then(|b| prep_core::pack::exam_of(&b).ok())
                .map(|(id, name)| {
                    if self.exams.get(&id).is_some() {
                        format!(
                            "«{name}» ({id}) è già installato: contenuti e libri verranno sostituiti, i progressi restano."
                        )
                    } else {
                        format!("Nuovo pacchetto esame «{name}» ({id}). Vuoi importarlo?")
                    }
                })
                .unwrap_or_else(|| {
                    "Un'altra app ha inviato un file di contenuti a Tremendous Preparator. Vuoi importarlo nell'esame attivo?"
                        .to_string()
                });
            self.open_dialog(Dialog::ImportIntent(p), "Importare il file ricevuto?", &desc, "Importa");
            return;
        }
        let next = files.into_iter().find(|p| !vfs::is_dir(p) && p.extension().is_none_or(|x| x != "tmp"));
        if let Some(p) = next {
            self.import_staged_file(p);
        }
    }

    pub(super) fn pick_pack(&mut self) {
        #[cfg(target_os = "android")]
        if let Err(e) = crate::android_pick_pack() {
            self.toast(format!("Selettore file non disponibile: {e}"));
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::pick_pack_file(self.store.base.join("import"));
        // sul computer: finestra di scelta file; l'annullamento esplicito NON ricade mai su Download
        #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
        {
            let import = self.store.base.join("import");
            spawn_background(move || {
                use crate::desktop_files::PickOutcome;
                let (picked, need_confirm) =
                    match crate::desktop_files::pick_file_outcome("Scegli il pacchetto contenuti") {
                        PickOutcome::Picked(p) => (Some(p), false),
                        PickOutcome::Cancelled => return,
                        PickOutcome::Unavailable => (newest_pack_download(), true),
                    };
                let msg = match picked.and_then(|p| std::fs::read(p).ok()) {
                    Some(bytes) => {
                        let _ = vfs::create_dir_all(&import);
                        let prefix = if need_confirm { "intent" } else { "pack" };
                        let dst = import.join(format!("{prefix}-{}.json.gz", chrono::Utc::now().timestamp_millis()));
                        let _ = vfs::write(&dst, &bytes);
                        None
                    }
                    None => Some("Nessun pacchetto trovato nella cartella Download"),
                };
                if let Some(m) = msg {
                    let _ = slint::invoke_from_event_loop(move || with_ctrl(|c| c.toast(m)));
                }
            });
        }
    }

    /// GitHub configurato: senza proprietario, repository e token il tasto Sincronizza non compare in Home
    pub(super) fn sync_configured(&self) -> bool {
        let s = self.store.settings();
        s.github_on && !s.owner.trim().is_empty() && !s.repo.trim().is_empty() && !s.token.trim().is_empty()
    }

    pub(super) fn save_settings(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let mut s = self.store.settings();
        s.owner = st.get_s_owner().trim().to_string();
        s.repo = st.get_s_repo().trim().to_string();
        s.branch = st.get_s_branch().trim().to_string();
        s.token = st.get_s_token().trim().to_string();
        match self.store.save_settings(&s) {
            Ok(()) => {
                self.refresh_settings_info();
                self.start_sync(true)
            }
            Err(e) => self.toast(format!("Errore: {e}")),
        }
    }
}

const MONTH_NAMES: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];

/// Primo giorno del mese di `today` spostato indietro di `back` mesi.
fn month_start(today: chrono::NaiveDate, back: i32) -> chrono::NaiveDate {
    use chrono::Datelike;
    let mut y = today.year();
    let mut m = today.month() as i32 - back;
    while m < 1 {
        m += 12;
        y -= 1;
    }
    // il mese dopo (back = -1): a dicembre è gennaio dell'anno dopo (prima la mappa di
    // dicembre restava vuota)
    while m > 12 {
        m -= 12;
        y += 1;
    }
    chrono::NaiveDate::from_ymd_opt(y, m as u32, 1).unwrap_or(today)
}

/// Mappa di calore di un mese: calendario a righe di settimane (dal lunedì), `back` mesi fa;
/// `hist[i]` = secondi di studio di `i` giorni fa. Intensità per durata assoluta.
pub(super) struct HeatMonth {
    pub cells: Vec<crate::HeatVM>,
    pub title: String,
    pub total: String,
    pub can_prev: bool,
}

pub(super) fn heat_month(hist: &[u32], today: chrono::NaiveDate, back: i32) -> HeatMonth {
    use chrono::Datelike;
    const DAYS: [&str; 7] = ["lun", "mar", "mer", "gio", "ven", "sab", "dom"];
    let start = month_start(today, back);
    let next = month_start(today, back - 1);
    let first = start - chrono::Duration::days(start.weekday().num_days_from_monday() as i64);
    let weeks = ((next - first).num_days() + 6) / 7;
    let known = |date: chrono::NaiveDate| {
        let i = (today - date).num_days();
        (i >= 0 && (i as usize) < hist.len()).then(|| hist[i as usize])
    };
    let mut cells = Vec::new();
    for k in 0..weeks * 7 {
        let date = first + chrono::Duration::days(k);
        if date < start || date >= next {
            cells.push(crate::HeatVM { level: -1, label: ss(""), day: ss(""), idx: -1 });
            continue;
        }
        let day = ss(date.day().to_string());
        let Some(secs) = known(date) else {
            // futuro o prima della storia conservata
            cells.push(crate::HeatVM { level: -2, label: ss(""), day, idx: -1 });
            continue;
        };
        let level = match secs {
            0 => 0,
            1..1800 => 1,
            1800..5400 => 2,
            5400..10800 => 3,
            _ => 4,
        };
        let what = if secs == 0 { "niente studio".to_string() } else { prep_core::group::fmt_secs(secs as u64) };
        cells.push(crate::HeatVM {
            idx: (today - date).num_days() as i32,
            level,
            label: ss(format!(
                "{} {}: {what}",
                DAYS[date.weekday().num_days_from_monday() as usize],
                date.format("%d/%m")
            )),
            day,
        });
    }
    let days: Vec<u32> =
        (0..(next - start).num_days()).filter_map(|d| known(start + chrono::Duration::days(d))).collect();
    let active: Vec<u32> = days.iter().copied().filter(|x| *x > 0).collect();
    let total = if active.is_empty() {
        "Nessuno studio registrato in questo mese".to_string()
    } else {
        format!(
            "{} in {} {} · record {}",
            prep_core::group::fmt_secs(active.iter().map(|x| *x as u64).sum()),
            active.len(),
            if active.len() == 1 { "giorno" } else { "giorni" },
            prep_core::group::fmt_secs(active.iter().copied().max().unwrap_or(0) as u64)
        )
    };
    // il mese prima ha ancora giorni nella storia?
    let prev_last = start - chrono::Duration::days(1);
    HeatMonth {
        cells,
        title: format!("{} {}", MONTH_NAMES[start.month0() as usize], start.year()),
        total,
        can_prev: ((today - prev_last).num_days() as usize) < hist.len(),
    }
}

impl Ctrl {
    /// Posizione (giri) e velocità (giri al secondo) da mostrare per una monoposto, a partire da
    /// quelle calcolate dagli stati ricevuti. Ogni stato nuovo corregge la stima fatta fin lì
    /// (ritardi del relay, moltiplicatore cambiato, orologio dell'altro dispositivo stimato
    /// meglio): invece di un salto, la macchina accelera o rallenta per qualche secondo finché
    /// non torna dove deve essere, senza mai fare marcia indietro. Solo uno scarto grande
    /// (mezzo giro, cioè un'app rimasta a lungo senza notizie) fa saltare al punto giusto.
    fn smooth_car(&mut self, id: &str, target: f64, vt: f64, racing: bool, now: f64) -> (f64, f64) {
        let (f, v) = match self.car_track.get(id).copied() {
            Some((f0, v0, t0)) => smooth_step(f0, v0, now - t0, target, vt, racing),
            None => (target, vt),
        };
        self.car_track.insert(id.to_string(), (f, v, now));
        (f, v)
    }

    /// Calendario del gruppo (settimana o mese): studio di tutti per giorno; il giorno toccato
    /// mostra chi ha studiato, quanto e su cosa.
    fn refresh_group_calendar(
        &mut self,
        all: &[(String, prep_core::group::Status, bool, i64)],
        today: chrono::NaiveDate,
        ck: &prep_core::group::Clock,
        me_id: &str,
    ) {
        use chrono::{Datelike, Duration};
        use prep_core::group::{fmt_secs, HIST_DAYS};
        const MONTHS: [&str; 12] = MONTH_NAMES;
        const DAYS: [&str; 7] = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"];
        // per membro: nome e studio per giorno (indice = giorni fa)
        let rows: Vec<(String, Vec<u32>, Option<&prep_core::group::Hist>)> = all
            .iter()
            .map(|(_, s, _, _)| {
                let h = s.hist.as_ref();
                (s.name.clone(), h.map(|h| h.on(today)).unwrap_or_else(|| vec![0; HIST_DAYS]), h)
            })
            .collect();
        let day_total = |i: i64| -> u64 {
            if !(0..HIST_DAYS as i64).contains(&i) {
                return 0;
            }
            rows.iter().map(|(_, v, _)| v[i as usize] as u64).sum()
        };
        let monday = |d: chrono::NaiveDate| d - Duration::days(d.weekday().num_days_from_monday() as i64);
        // intervallo mostrato: settimana o mese (con le settimane complete attorno)
        let (first, last, title, from, to) = if self.gcal_month {
            let mut y = today.year();
            let mut m = today.month() as i32 - self.gcal_off;
            while m < 1 {
                m += 12;
                y -= 1;
            }
            let start = chrono::NaiveDate::from_ymd_opt(y, m as u32, 1).unwrap_or(today);
            let next = if m == 12 {
                chrono::NaiveDate::from_ymd_opt(y + 1, 1, 1)
            } else {
                chrono::NaiveDate::from_ymd_opt(y, m as u32 + 1, 1)
            }
            .unwrap_or(today);
            let end = next - Duration::days(1);
            let grid_end = monday(end) + Duration::days(6);
            (monday(start), grid_end, format!("{} {y}", MONTHS[m as usize - 1]), start, end)
        } else {
            let start = monday(today) - Duration::weeks(self.gcal_off as i64);
            let end = start + Duration::days(6);
            let title = if start.month() == end.month() {
                format!("{} – {} {}", start.day(), end.day(), MONTHS[end.month0() as usize])
            } else {
                format!(
                    "{} {} – {} {}",
                    start.day(),
                    MONTHS[start.month0() as usize],
                    end.day(),
                    MONTHS[end.month0() as usize]
                )
            };
            (start, end, title, start, end)
        };
        let days: Vec<chrono::NaiveDate> = (0..=(last - first).num_days()).map(|k| first + Duration::days(k)).collect();
        let max = days.iter().map(|d| day_total((today - *d).num_days())).max().unwrap_or(0).max(1);
        let cells: Vec<crate::GHeatVM> = days
            .iter()
            .map(|d| {
                let i = (today - *d).num_days();
                let inside = *d >= from && *d <= to;
                let known = (0..HIST_DAYS as i64).contains(&i);
                let secs = day_total(i);
                crate::GHeatVM {
                    day: ss(d.day().to_string()),
                    idx: if inside && known { i as i32 } else { -1 },
                    level: if !inside || !known {
                        -1
                    } else if secs == 0 {
                        0
                    } else {
                        (1 + (secs * 3 / max) as i32).min(4)
                    },
                    sel: inside && known && self.gcal_sel == Some(i),
                    today: i == 0,
                }
            })
            .collect();
        // classifica del giorno toccato: punti di quel giorno, poi tempo e su cosa
        let (mut rank, mut rank_title, mut rank_note) = (Vec::new(), String::new(), String::new());
        if let Some(i) = self.gcal_sel.filter(|i| (0..HIST_DAYS as i64).contains(i)) {
            let d = today - Duration::days(i);
            let refs = all.iter().map(|(id, s, _, _)| (id.as_str(), s));
            let order = prep_core::group::day_standings(refs, ck, i as usize);
            // chi non ha studiato non si nomina
            let on: Vec<_> = order.into_iter().filter(|r| r.2 >= 0.5 || r.3 > 0).collect();
            let total: u64 = on.iter().map(|r| r.3).sum();
            rank_title = format!(
                "{}{} {} {} · {}",
                if i == 0 { "Oggi, " } else { "" },
                DAYS[d.weekday().num_days_from_monday() as usize],
                d.day(),
                MONTHS[d.month0() as usize],
                if on.is_empty() { "nessuno ha studiato".to_string() } else { format!("{} in tutto", fmt_secs(total)) }
            );
            let mut notes = Vec::new();
            let names =
                |v: &[&prep_core::group::Status]| v.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ");
            let unknown: Vec<&prep_core::group::Status> = all
                .iter()
                .filter(|(id, s, _, _)| i > 0 && s.hist.is_none() && !on.iter().any(|r| r.0 == id.as_str()))
                .map(|(_, s, _, _)| s)
                .collect();
            if !unknown.is_empty() {
                notes.push(format!("Ancora nessun dato da: {}", names(&unknown)));
            }
            rank_note = notes.join("\n");
            let photos: Vec<Option<slint::Image>> = on
                .iter()
                .map(|r| r.1.photo.clone())
                .collect::<Vec<_>>()
                .into_iter()
                .map(|h| self.photo_image(&h))
                .collect();
            rank = on
                .iter()
                .zip(photos)
                .enumerate()
                .map(|(k, ((id, s, pts, secs), photo))| {
                    let me = *id == me_id;
                    let what = s.hist.as_ref().map(|h| h.what_on(today, i as usize)).unwrap_or_default();
                    let on: Vec<String> =
                        what.iter().take(2).map(|(k, v)| format!("{k} {}", fmt_tile(*v as u64))).collect();
                    RankVM {
                        car: Default::default(),
                        pos: k as i32 + 1,
                        id: ss(*id),
                        name: ss(if me { format!("{} (tu)", s.name) } else { s.name.clone() }),
                        color: slint::Color::from_argb_encoded(s.color),
                        value: ss(format!("{} pt", fmt_pts(*pts))),
                        time: ss(fmt_tile(*secs)),
                        status: ss(on.join(", ")),
                        me,
                        has_photo: photo.is_some(),
                        photo: photo.unwrap_or_default(),
                        initial: ss(s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()),
                        ..Default::default()
                    }
                })
                .collect();
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        if let Some(m) = sync_model(st.get_gcal_cells(), cells) {
            st.set_gcal_cells(m);
        }
        st.set_gcal_title(ss(title));
        st.set_gcal_month(self.gcal_month);
        if let Some(m) = sync_model(st.get_day_rank(), rank) {
            st.set_day_rank(m);
        }
        st.set_day_rank_title(ss(rank_title));
        st.set_day_rank_note(ss(rank_note));
        // si torna indietro finché c'è storia (12 settimane)
        st.set_gcal_can_prev((today - first).num_days() + 7 < HIST_DAYS as i64);
        st.set_gcal_can_next(self.gcal_off > 0);
    }
}

/// Etichetta del malus in corso di un membro (in classifica): bandiera gialla col blocco ancora
/// attivo, o il ×0,5 della concentrazione rotta con i minuti che mancano.
fn malus_label(s: &prep_core::group::Status, now: i64) -> String {
    if s.short_until > now {
        let t = chrono::DateTime::from_timestamp(s.short_until, 0)
            .map(|d| d.with_timezone(&Local).format("%H:%M").to_string())
            .unwrap_or_default();
        format!("⚡ bonus sospeso · fino alle {t}")
    } else if s.chute_until > now {
        format!("×0,5 · {}′", (s.chute_until - now + 59) / 60)
    } else {
        String::new()
    }
}

/// Registro della pista per le prove con più istanze (`PREP_RACELOG=1`, solo desktop).
fn race_log() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("PREP_RACELOG").is_some())
    }
    #[cfg(target_arch = "wasm32")]
    false
}

/// Un passo della correzione graduale di [`Ctrl::smooth_car`]: dalla posizione mostrata `f0`
/// con velocità `v0` di `dt` secondi fa, verso `target` con velocità vera `vt`.
fn smooth_step(f0: f64, v0: f64, dt: f64, target: f64, vt: f64, racing: bool) -> (f64, f64) {
    // in quanti secondi si recupera lo scarto; oltre `SNAP` giri si salta; ferma ai box, resta
    // fino a `HOLD` giri più avanti piuttosto che tornare indietro
    const TAU: f64 = 2.5;
    const SNAP: f64 = 0.5;
    const HOLD: f64 = 0.1;
    let p = f0 + v0 * dt.clamp(0.0, 10.0);
    let err = target - p;
    if err.abs() > SNAP {
        (target, vt)
    } else if racing {
        // mai ferma né all'indietro: al più rallenta a un quarto
        (p, (vt + err / TAU).max(vt * 0.25))
    } else if (-HOLD..=0.0).contains(&err) {
        (p, 0.0)
    } else {
        (target, 0.0)
    }
}

/// Vetrina degli effetti (solo modalità dimostrativa): la propria macchina con ritmo al massimo e
/// concentrazione, e attorno una macchina per effetto.
/// Al passo 2 cambiano alcuni effetti (record, paracadute, piano, ritmo, compagni), per vedere
/// come partono.
fn fx_showcase(cars: &mut Vec<CarVM>, stage: u8) {
    let two = stage >= 2;
    let Some(me) = cars.iter_mut().find(|c| c.me) else { return };
    // la propria: ritmo al massimo, concentrazione e primo in classifica; attorno gli altri
    me.fx = 1 | 4 | 256;
    me.mult = 4.5;
    me.level = 1.0;
    let base = me.clone();
    let list: [(&str, u32, f32, f32, i32, f32, f32); 6] = [
        ("A", 0xffe53935, 0.012, -1.0, 2 | 1, 2.5, 0.3),
        ("B", 0xff43a047, -0.012, 1.0, 64, 1.2, 0.0),
        ("C", 0xff8e24aa, 0.024, 1.0, 8, 0.8, 0.0),
        ("D", 0xfffb8c00, -0.024, -1.0, 16, 1.1, 0.0),
        ("E", 0xff00acc1, 0.036, 0.0, 32, 1.0, 0.0),
        ("F", 0xff6d4c41, -0.036, 0.0, if two { 128 | 512 } else { 512 }, 1.0, 0.0),
    ];
    for (label, color, df, lane, fx, mult, level) in list {
        let mut c = base.clone();
        c.id = ss(format!("demo-{label}"));
        c.label = ss(label);
        // nomi finti per i cartellini, senza foto (si vede l'iniziale)
        let name = ["Bea", "Marta", "Iacopo", "Nicolò", "Ada", "Leo"][(label.as_bytes()[0] - b'A') as usize];
        c.name = ss(name);
        c.initial = ss(&name[..1]);
        c.has_photo = false;
        c.photo = Default::default();
        c.me = false;
        // corrono anche se non si è in pista
        (c.racing, c.pit, c.parked) = (true, false, false);
        c.color = slint::Color::from_argb_encoded(color);
        c.f += df;
        c.lane = lane;
        c.fx = fx;
        // la scia dei compagni come con un solo compagno in pista; il piano fatto a metà
        c.others = if two { 3 } else { 1 };
        c.plan = if two { 0.75 } else { 0.5 };
        c.mult = mult;
        c.level = if two && label == "A" { 1.0 } else { level };
        c.chute = two && label == "E";
        cars.push(c);
    }
}

/// Sessione di studio in corso, salvata per riprenderla se l'app viene chiusa dal sistema o il
/// telefono si riavvia durante la concentrazione.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct SavedSession {
    /// 0 nessuna, 1 in pista, 2 pit stop
    state: i32,
    /// inizio del tratto in corso (in pista) o della sosta (pit stop)
    since: i64,
    /// quando è iniziata la sessione
    started: i64,
    /// tratto di studio con i suoi effetti (punteggio)
    #[serde(default)]
    run: prep_core::score::Run,
    /// inizio della sessione (per tenerne aperta una sola tra i propri dispositivi)
    #[serde(default)]
    session: i64,
    /// moltiplicatore del tratto in corso (con e senza concentrazione): ripreso dopo una
    /// chiusura, il tratto vale quanto valeva prima (non quanto vale all'avvio, quando la
    /// concentrazione non è ancora tornata)
    #[serde(default)]
    seg: Option<(f64, f64)>,
}

/// Stato persistito della sessione condivisa con un altro proprio dispositivo:
/// consente di premere «Termina» anche offline e dopo una chiusura forzata (B3).
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct TwinPersist {
    /// `(dispositivo, raw_since, istante_locale)` della sessione a cui la concentrazione si è unita
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joined: Option<(String, i64, i64)>,
    /// `(dispositivo, raw_since, istante_locale)` di una richiesta «Termina» ancora da consegnare
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stop: Option<(String, i64, i64)>,
}

const TWIN_STATE_TTL: i64 = 24 * 3600;

impl Ctrl {
    pub(super) fn session_path(&self) -> PathBuf {
        self.store.base.join("study_session.json")
    }

    fn twin_state_path(&self) -> PathBuf {
        self.store.base.join("twin_state.json")
    }

    pub(super) fn load_twin_state(&mut self) {
        let now = Self::now_secs();
        let Some(p): Option<TwinPersist> =
            vfs::read_to_string(&self.twin_state_path()).ok().and_then(|t| serde_json::from_str(&t).ok())
        else {
            return;
        };
        let keep = |o: Option<(String, i64, i64)>| {
            o.filter(|(d, s, ts)| !d.is_empty() && *s > 0 && now - *ts < TWIN_STATE_TTL).map(|(d, s, _)| (d, s))
        };
        let had = p.joined.is_some() || p.stop.is_some();
        self.joined_twin = keep(p.joined);
        self.twin_stop = keep(p.stop);
        if had && (self.joined_twin.is_none() && self.twin_stop.is_none()) {
            let _ = vfs::remove_file(&self.twin_state_path());
        }
    }

    pub(super) fn save_twin_state(&self) {
        let now = Self::now_secs();
        if self.joined_twin.is_none() && self.twin_stop.is_none() {
            let _ = vfs::remove_file(&self.twin_state_path());
            return;
        }
        let p = TwinPersist {
            joined: self.joined_twin.as_ref().map(|(d, s)| (d.clone(), *s, now)),
            stop: self.twin_stop.as_ref().map(|(d, s)| (d.clone(), *s, now)),
        };
        if let Ok(t) = serde_json::to_string(&p) {
            let _ = vfs::write(&self.twin_state_path(), t.as_bytes());
        }
    }

    fn save_study_session(&self, now: i64) {
        use prep_core::group::State;
        let s = SavedSession {
            state: match self.shown_state() {
                State::Idle => 0,
                State::Studying => 1,
                State::Pause => 2,
            },
            since: self.study_since.or(self.pit_since).unwrap_or(now),
            started: now,
            run: self.run.clone(),
            session: self.session_start,
            seg: self.study_seg,
        };
        if s.state == 0 {
            let _ = vfs::remove_file(&self.session_path());
        } else if let Ok(t) = serde_json::to_string(&s) {
            let _ = vfs::write(&self.session_path(), t.as_bytes());
        }
    }

    /// All'avvio: se la concentrazione tiene ancora una sessione aperta, la si riprende (il tempo
    /// passato da allora conta, al massimo 6 ore come ogni tratto). `false` se non c'è niente da
    /// riprendere.
    pub(super) fn restore_study_session(&mut self) -> bool {
        use prep_core::group::State;
        let now = Self::now_secs();
        let Some(j) = crate::focus::state().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
            let _ = vfs::remove_file(&self.session_path());
            if self.joined_twin.take().is_some() {
                self.save_twin_state();
            }
            if self.study_log.sess_close_orphan(now) {
                let _ = self.study_log.save(&self.store.base);
            }
            return false;
        };
        let session = j["session"].as_i64().unwrap_or(0);
        if !j["armed"].as_bool().unwrap_or(false) || session == 0 {
            // nessuna sessione di concentrazione da riprendere: rimuovi eventuali avanzi (B4/B6b)
            let _ = vfs::remove_file(&self.session_path());
            if self.joined_twin.take().is_some() {
                self.save_twin_state();
            }
            if self.study_log.sess_close_orphan(now) {
                let _ = self.study_log.save(&self.store.base);
            }
            return false;
        }
        let saved: SavedSession = vfs::read_to_string(&self.session_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        // nessuna sessione salvata qui: era la concentrazione unita a quella di un altro proprio
        // dispositivo (lo stato nativo copiava il suo). Niente sessione propria (che poi cederebbe
        // con una bandiera gialla finta): lo stato nativo resta com'è, lo riallinea l'altro
        if saved.since == 0 {
            if self.study_log.sess_close_orphan(now) {
                let _ = self.study_log.save(&self.store.base);
            }
            return true;
        }
        let until = j["until"]
            .as_i64()
            .map(|ms| ms / 1000)
            .filter(|&u| u > 0)
            .or_else(|| self.study_log.focus.as_ref().map(|b| b.until))
            .unwrap_or(0);
        if let Some(end) = prep_core::group::restore_end(saved.since, now, until, session == 1) {
            if session == 1 && end > saved.since {
                let ok = |x: f64| x.is_finite() && x > 0.0 && x <= prep_core::score::CAP;
                let mult = saved.seg.map(|(m, _)| m).filter(|m| ok(*m)).unwrap_or(1.0);
                let what = self.doing();
                self.study_log.add_exam_seg(saved.since, end, &what, &self.last_exam, mult, 0.0, &Local);
                self.study_log.sess_close_orphan(end);
                self.toast("Blocco scaduto: studio contato fino alla scadenza");
            } else {
                self.study_log.sess_close_orphan(saved.since);
            }
            let _ = vfs::remove_file(&self.session_path());
            let _ = self.study_log.save(&self.store.base);
            crate::focus::session(0);
            return false;
        }
        let since = if saved.since > 0 && now - saved.since < 6 * 3600 { saved.since } else { now };
        if session == 2 {
            self.study_state = State::Pause;
            self.pit_since = Some(since);
            self.study_since = None;
        } else {
            self.study_state = State::Studying;
            self.study_since = Some(since);
            let ok = |x: f64| x.is_finite() && x > 0.0 && x <= prep_core::score::CAP;
            self.study_seg = saved.seg.filter(|(m, p)| ok(*m) && ok(*p));
        }
        self.run = saved.run.clone();
        self.session_start = if saved.session > 0 { saved.session } else { since };
        // il registro di sessione deve corrispondere alla sessione ripristinata
        match self.study_log.sess.as_ref().map(|l| l.start) {
            Some(s) if s == self.session_start => {}
            Some(_) => {
                self.study_log.sess_close_orphan(now);
                self.study_log.sess_begin(self.session_start);
                let _ = self.study_log.save(&self.store.base);
            }
            None => {
                self.study_log.sess_begin(self.session_start);
                let _ = self.study_log.save(&self.store.base);
            }
        }
        if session != 2 && self.run.since.is_none() {
            self.run.since = Some(since);
        }
        crate::focus::session(session as i32);
        self.toast("Concentrazione ancora attiva: la sessione di studio continua");
        true
    }
}

impl Ctrl {
    /// Notifica fissa della sessione di studio (Android): a ogni cambio di stato e ogni 30 s.
    /// Cronometro sul tratto in corso; avanzamento a segmenti da 25 minuti (gli scatti del
    /// ritmo) fino a 200, o in pausa i minuti della sosta fino ai 10 di un pit stop perfetto.
    fn study_notify(&mut self, now: i64) {
        use prep_core::group::{fmt_secs, State};
        let code = match self.shown_state() {
            State::Idle => 0,
            State::Studying => 1,
            State::Pause => 2,
        };
        // lo stato della concentrazione (chiamata al sistema): ogni secondo con una sessione o
        // un blocco in corso, altrimenti ogni 5 (un blocco nuovo parte dall'app, che lo segna)
        let ask = code != 0 || self.focus_on || self.study_notified.1 >= 10 || now % 5 == 0;
        let focus_state = if ask {
            crate::focus::state().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        } else {
            None
        };
        let focus_until = focus_state.as_ref().and_then(|j| j["until"].as_i64()).unwrap_or(0);
        let focus_on = focus_state.as_ref().and_then(|j| j["active"].as_bool()).unwrap_or(false);
        // l'inizio e la fine della concentrazione cambiano notifica: subito, non al prossimo giro
        let key = code + if focus_on { 10 } else { 0 };
        // anche senza sessione: il mezzo sta pure sulla notifica del piano di oggi
        self.notify_car();
        let (last, last_key) = self.study_notified;
        if key == last_key && (key == 0 || now - last < 30) {
            return;
        }
        self.study_notified = (now, key);
        if key == 0 {
            crate::study_notify(r#"{"state":0}"#);
            return;
        }
        let color = self.accent.unwrap_or(crate::palette::DEFAULT_SEED);
        let mut json = serde_json::json!({
            "state": code,
            "color": color,
            // il proprio mezzo sulla barra: corre in pista, fermo ai box
            "moving": self.shown_state() == State::Studying && self.store.settings().reduce_motion != 1,
        });
        if code != 0 {
            let today = self.my_group_status(now, false).today;
            let doing = self.doing();
            let (title, since, progress, max, segment) = if self.shown_state() == State::Studying {
                let streak = self.run.streak(now);
                let sc = self.score_now(now);
                (
                    format!("In pista ×{} · oggi {}", fmt_mult(sc.mult), fmt_secs(today)),
                    now - streak,
                    (streak / 60).min(200),
                    200,
                    25,
                )
            } else {
                let start = self.pit_since.unwrap_or(now);
                let mins = (now - start).max(0) / 60;
                (format!("Pit stop · oggi {}", fmt_secs(today)), start, mins.min(10), 10, 10)
            };
            json["title"] = title.into();
            json["text"] = doing.into();
            json["since"] = (since * 1000).into();
            json["progress"] = progress.into();
            json["max"] = max.into();
            json["segment"] = segment.into();
        }
        if focus_on {
            json["focus"] = self.focus_notice(now, focus_until);
        }
        crate::study_notify(&json.to_string());
    }

    /// La notifica della concentrazione (Android): fine e minuti che mancano, obiettivi di oggi
    /// (uno spicchio della barra per obiettivo, grande quanto le sue domande, nel colore della
    /// materia), quello su cui si è e la gara. I pulsanti aprono solo l'app: si conferma lì.
    fn focus_notice(&mut self, now: i64, until_ms: i64) -> serde_json::Value {
        use prep_core::group::State;
        let today = Local::now().date_naive();
        let done = prep_core::plan::done_on(&self.content, &self.history, today);
        let goals: Vec<(String, u32, u32, u32)> = self
            .today_goals()
            .map(|g| {
                g.topics
                    .iter()
                    .zip(&g.targets)
                    .map(|(t, &target)| {
                        let name = self.content.topic(t).map(|x| x.name.clone()).unwrap_or_else(|| t.clone());
                        (name, (*done.get(t).unwrap_or(&0)).min(target), target, self.subject_argb(t))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let end = (until_ms > now * 1000).then(|| {
            chrono::DateTime::from_timestamp_millis(until_ms)
                .map(|t| t.with_timezone(&Local).format("%H:%M").to_string())
                .unwrap_or_default()
        });
        let start = self.study_log.focus.as_ref().map(|b| b.start * 1000).unwrap_or(0);
        let (title, lines) = focus_lines(
            end.as_deref(),
            ((until_ms - now * 1000).max(0) as u64).div_ceil(60_000),
            &goals,
            self.shown_state(),
            self.pit_since.map(|t| (now - t).max(0) / 60),
            &self.notify_race,
        );
        let mut actions = vec![serde_json::json!(["studia", "Studia ora"])];
        actions.push(match self.shown_state() {
            State::Studying => serde_json::json!(["box", "Pit stop"]),
            State::Pause => serde_json::json!(["box", "Riprendi ora"]),
            State::Idle => serde_json::json!(["box", "In pista"]),
        });
        if self.shown_state() != State::Idle {
            actions.push(serde_json::json!(["termina", "Termina"]));
        }
        serde_json::json!({
            "title": title,
            "lines": lines,
            "until": end.as_ref().map_or(0, |_| until_ms),
            "start": start,
            "plan": goals.iter().map(|(_, d, t, c)| serde_json::json!({"size": t, "done": d, "color": c})).collect::<Vec<_>>(),
            "actions": actions,
        })
    }

    /// Colore della materia dell'argomento (ARGB), chiaro per stare sul fondo della notifica.
    pub(super) fn subject_argb(&self, topic: &str) -> u32 {
        const CHIARI: [u32; 6] = [0x9ECAFF, 0x7DD99A, 0xFFB4A8, 0xD0BCFF, 0xFFB870, 0x80D5D4];
        let own = self.content.subject_of_topic(topic).and_then(|s| prep_core::icons::parse_color(&s.color));
        0xff00_0000 | own.unwrap_or(CHIARI[self.subject_n(topic).max(0) as usize % 6])
    }

    /// Pulsante della notifica (scritto da MainActivity in `import/`): porta solo dove si decide.
    pub(super) fn notify_action(&mut self, verb: &str) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        match verb {
            "studia" => {
                // a quiz aperto resta lì; altrimenti «Come vuoi studiarlo?» del prossimo obiettivo
                if st.get_page() == 3 {
                    return;
                }
                let today = Local::now().date_naive();
                let done = prep_core::plan::done_on(&self.content, &self.history, today);
                let next = self.today_goals().and_then(|g| {
                    g.topics
                        .iter()
                        .zip(&g.targets)
                        .find(|(t, &n)| *done.get(*t).unwrap_or(&0) < n)
                        .map(|(t, _)| t.clone())
                });
                if let Some(t) = next {
                    st.set_focus_dock_open(false);
                    self.goals_play(t, false);
                    st.set_gp_open(true);
                }
            }
            // un avviso di studio: subito la prima domanda
            "pausa" if st.get_page() != 3 && self.load_saved_quiz().is_some() => self.resume_quiz(),
            "pausa" | "obiettivo" | "carte" | "errori" | "cinque" | "tre" if st.get_page() != 3 => self.play_of(verb),
            "box" | "termina" => st.set_focus_dock_open(true),
            // la pagina del piano (a quiz aperto resta lì)
            "piano" if st.get_page() != 3 => {
                st.set_focus_dock_open(false);
                self.set_page(super::P_GOALS);
                let v = st.get_goals_view();
                if v > 0 {
                    self.plan_view(v);
                }
            }
            _ => {}
        }
    }
}

/// Riga della gara per la notifica.
fn race_line(circuit: &str, laps: u64, pos: usize, members: usize) -> String {
    if members <= 1 {
        format!("Circuito {circuit} · giro {} · in pista da solo", laps + 1)
    } else {
        format!("Circuito {circuit} · giro {} · {pos}° in squadra", laps + 1)
    }
}

/// Titolo e righe della notifica della concentrazione. `goals`: nome, fatte, da fare, colore.
fn focus_lines(
    end: Option<&str>,
    minutes_left: u64,
    goals: &[(String, u32, u32, u32)],
    state: prep_core::group::State,
    pit_minutes: Option<i64>,
    race: &str,
) -> (String, Vec<String>) {
    use prep_core::group::State;
    let title = match end {
        Some(e) => format!("Concentrazione · fino alle {e}"),
        None => "Concentrazione · fino a «Termina»".to_string(),
    };
    let mut first = match end {
        Some(_) if minutes_left == 1 => "Ancora 1 minuto".to_string(),
        Some(_) => format!("Ancora {minutes_left} minuti"),
        None => "Blocco finito, sessione aperta".to_string(),
    };
    if !goals.is_empty() {
        let ok = goals.iter().filter(|g| g.1 >= g.2).count();
        first += &format!(" · {ok} di {} obiettivi", goals.len());
    }
    let mut lines = vec![first];
    let mut todo = goals.iter().filter(|g| g.1 < g.2);
    let now = todo.next();
    let then = todo.next().map(|g| format!(" · poi {}", g.0)).unwrap_or_default();
    match (state, now) {
        (State::Pause, Some(g)) => {
            lines.push(format!("Ai box da {} min · poi {}", pit_minutes.unwrap_or(0), g.0));
        }
        (State::Pause, None) => lines.push(format!("Ai box da {} min", pit_minutes.unwrap_or(0))),
        (_, Some(g)) => lines.push(format!("Ora: {} · {} di {}{then}", g.0, g.1, g.2)),
        (_, None) if !goals.is_empty() => lines.push("Obiettivi di oggi fatti".to_string()),
        _ => {}
    }
    if !race.is_empty() {
        lines.push(race.to_string());
    }
    (title, lines)
}

/// Fotogrammi del mezzo che corre sulla barra della notifica, e loro lato in pixel.
const NOTIFY_FRAMES: usize = 4;
const NOTIFY_SIDE: usize = 96;

impl Ctrl {
    /// Il proprio mezzo di lato per la barra delle notifiche (Android): `NOTIFY_FRAMES` immagini di
    /// corsa in `notifica/mezzo-<k>.png` e una da fermo in `mezzo-fermo.png`, con gli abiti
    /// dell'armadietto. Rifatte solo quando cambiano skin, colore o abiti (anche scelti su un altro
    /// proprio dispositivo), e allora le notifiche a schermo si aggiornano.
    pub(super) fn notify_car(&mut self) {
        let set = self.store.settings();
        let skin = prep_px::draw::skin_id(&set.car_skin).to_string();
        let v = abiti_v(&set.car_abiti);
        let c = self.my_color() & 0xff_ffff;
        let key = format!("{skin}-{c:06x}-{v:x}");
        if self.notify_car == key {
            return;
        }
        self.notify_car = key;
        if !cfg!(target_os = "android") || self.draw_notify_car(&skin, c, v) {
            // quella dello studio riparte col mezzo nuovo al prossimo giro, senza aspettare i 30 s
            self.study_notified.0 = 0;
            crate::notify_car();
        }
    }

    fn draw_notify_car(&self, skin: &str, c: u32, v: u64) -> bool {
        let dir = self.store.base.join("notifica");
        let _ = std::fs::create_dir_all(&dir);
        // ritagliati attorno al mezzo: la barra lo disegna alto sempre uguale, quindi il vuoto
        // sopra e sotto lo farebbe piccolo
        let (w, h, fr) =
            prep_px::models::ritaglia(&prep_px::models::di_lato(skin, c, v, NOTIFY_FRAMES, NOTIFY_SIDE), NOTIFY_SIDE);
        fr.len() == NOTIFY_FRAMES + 1
            && fr.iter().enumerate().all(|(k, f)| {
                let name = if k < NOTIFY_FRAMES { format!("mezzo-{k}.png") } else { "mezzo-fermo.png".to_string() };
                let png = png_argb(f, w, h);
                !png.is_empty() && prep_core::store::write_atomic_private(&dir.join(name), &png).is_ok()
            })
    }
}

/// Il mezzo di lato in corsa, più quello fermo in fondo, per la striscia dei punti a fine quiz.
pub(super) fn side_frames(skin: &str, c: u32, abiti: &str) -> Vec<slint::Image> {
    let skin = prep_px::draw::skin_id(skin);
    let (w, h, fr) = prep_px::models::ritaglia(
        &prep_px::models::di_lato(skin, c, abiti_v(abiti), NOTIFY_FRAMES, NOTIFY_SIDE),
        NOTIFY_SIDE,
    );
    fr.iter()
        .filter(|f| w > 0 && f.len() == w * h)
        .map(|f| {
            let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w as u32, h as u32);
            for (o, p) in buf.make_mut_slice().iter_mut().zip(f) {
                *o = slint::Rgba8Pixel::new((p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8);
            }
            slint::Image::from_rgba8(buf)
        })
        .collect()
}

/// Immagine PNG da pixel ARGB (0 = trasparente), larga `w` e alta `h`; vuota se non riesce.
fn png_argb(px: &[u32], w: usize, h: usize) -> Vec<u8> {
    if w == 0 || px.len() != w * h {
        return vec![];
    }
    let raw: Vec<u8> = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect();
    let Some(im) = image::RgbaImage::from_raw(w as u32, h as u32, raw) else { return vec![] };
    let mut out = std::io::Cursor::new(Vec::new());
    if im.write_to(&mut out, image::ImageFormat::Png).is_err() {
        return vec![];
    }
    out.into_inner()
}

/// Punti con il separatore delle migliaia («12.480»).
pub(super) fn fmt_pts(p: f64) -> String {
    let n = p.max(0.0).round() as u64;
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

impl Ctrl {
    /// Moltiplicatore dei punti adesso (vedi prep_core::score).
    pub(super) fn score_now(&self, now: i64) -> prep_core::score::Score {
        // bandiera gialla: il bonus della concentrazione è sospeso fino alla fine del blocco
        let yellow = self.study_log.focus.as_ref().is_some_and(|b| b.yellow(now));
        let focus = if yellow { 0 } else { u32::from(self.focus_on) + self.twin_focus(now) };
        let mut s = self.score_with(now, focus);
        if yellow && self.study_state == prep_core::group::State::Studying {
            s.fx |= prep_core::score::FX_YELLOW;
        }
        s
    }

    /// Punteggio adesso con `focus` concentrazioni attive (0: senza il loro bonus).
    pub(super) fn score_with(&self, now: i64, focus: u32) -> prep_core::score::Score {
        let oggi = Local::now().date_naive();
        let secs = self.study_log.combined().day(oggi) + self.study_since.map(|t| (now - t).max(0) as u64).unwrap_or(0);
        self.score_on(now, focus, self.sday_boost(oggi, secs))
    }

    /// Come [`Ctrl::score_with`], col bonus del giorno `boost`.
    fn score_on(&self, now: i64, focus: u32, boost: prep_core::studyday::Boost) -> prep_core::score::Score {
        use prep_core::group::State;
        if self.study_state != State::Studying {
            return prep_core::score::Score::ONE;
        }
        let today = self.study_log.combined().day(Local::now().date_naive())
            + self.study_since.map(|t| (now - t).max(0) as u64).unwrap_or(0);
        // la scia è di chi è in pista
        let others = if self.study_auto { 0 } else { self.racing_others };
        let mut s = self.run.score_day(now, focus, others, today, self.plan_frac, boost);
        let now_ms = Utc::now().timestamp_millis();
        if self.pb_until > now_ms {
            s.fx |= prep_core::score::FX_PB;
        }
        // concentrazione rotta a forza: ×0,5 al posto di tutto il resto (anche dagli altri
        // propri dispositivi)
        let debuff = self.study_log.others.values().map(|o| o.debuff_until).fold(self.study_log.debuff_until, i64::max);
        if debuff > now {
            s.mult = prep_core::group::DEBUFF_MULT;
        }
        s
    }

    /// Altri propri dispositivi in concentrazione (sentiti da poco): si sommano alla sessione
    /// aperta qui (la prima concentrazione vale +1,0, ognuna in più +0,1).
    pub(super) fn twin_focus(&self, now: i64) -> u32 {
        self.own_devs.values().filter(|(s, at)| s.focus && now - at < 35).count() as u32
    }
}

/// Moltiplicatore all'italiana: una cifra decimale con la virgola (×0,5, ×2,2).
pub(super) fn fmt_mult(m: impl Into<f64>) -> String {
    format!("{:.1}", m.into()).replace('.', ",")
}

/// Tempo nei riquadri stretti della scheda della monoposto: senza secondi oltre il minuto.
pub(super) fn fmt_tile(s: u64) -> String {
    let (h, m) = (s / 3600, (s % 3600) / 60);
    if h > 0 {
        format!("{h} h {m:02}′")
    } else if m > 0 {
        format!("{m} min")
    } else {
        format!("{s} s")
    }
}

/// Per la diagnostica: che messaggio del gruppo è (epoca e impronta della chiave dei sigillati,
/// mai il contenuto).
fn msg_kind(msg: &prep_core::group::GroupMsg) -> String {
    use prep_core::group::GroupMsg;
    match msg {
        GroupMsg::Sealed { epoch, kid, .. } if kid.is_empty() => {
            format!("sigillato epoca {epoch} (versione senza impronta)")
        }
        GroupMsg::Sealed { epoch, kid, .. } => format!("sigillato epoca {epoch} · chiave {kid}"),
        GroupMsg::Info { epoch, removed, .. } => format!("impostazioni epoca {epoch} · rimossi {}", removed.len()),
        GroupMsg::Keys { epoch, boxes, .. } => format!("consegna di chiave epoca {epoch} · {} caselle", boxes.len()),
        GroupMsg::JoinReq { name, .. } => format!("richiesta di entrare ({name})"),
        GroupMsg::PhotoGet { .. } | GroupMsg::Photo { .. } => "foto".into(),
        GroupMsg::Ping { .. } => "avviso".into(),
        _ => "altro".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{focus_lines, month_start, png_argb, race_line, smooth_step};
    use prep_core::group::State;

    #[test]
    fn notifica_della_concentrazione() {
        let g = |n: &str, d, t| (n.to_string(), d, t, 0xff9ecaffu32);
        let goals = [g("Cinematica", 10, 10), g("Acidi e basi", 4, 10), g("Ottica", 0, 8)];
        let (t, l) =
            focus_lines(Some("18:30"), 42, &goals, State::Studying, None, "Circuito Monza · giro 3 · 2° in squadra");
        assert_eq!(t, "Concentrazione · fino alle 18:30");
        assert_eq!(
            l,
            [
                "Ancora 42 minuti · 1 di 3 obiettivi",
                "Ora: Acidi e basi · 4 di 10 · poi Ottica",
                "Circuito Monza · giro 3 · 2° in squadra"
            ]
        );
        let (_, l) = focus_lines(Some("18:30"), 1, &goals, State::Pause, Some(4), "");
        assert_eq!(l, ["Ancora 1 minuto · 1 di 3 obiettivi", "Ai box da 4 min · poi Acidi e basi"]);
        // blocco scaduto con la sessione aperta, senza obiettivi né gruppo
        let (t, l) = focus_lines(None, 0, &[], State::Studying, None, "");
        assert_eq!(t, "Concentrazione · fino a «Termina»");
        assert_eq!(l, ["Blocco finito, sessione aperta"]);
        let done = [g("Cinematica", 10, 10)];
        assert_eq!(focus_lines(Some("9:00"), 5, &done, State::Studying, None, "").1[1], "Obiettivi di oggi fatti");
        assert_eq!(race_line("Monza", 0, 1, 1), "Circuito Monza · giro 1 · in pista da solo");
        assert_eq!(race_line("Monza", 2, 3, 5), "Circuito Monza · giro 3 · 3° in squadra");
    }

    #[test]
    fn mezzo_della_notifica_in_png() {
        let (w, h, fr) = prep_px::models::ritaglia(&prep_px::models::di_lato("mono", 0x2b8fd6, 0, 1, 96), 96);
        let f = &fr[0];
        let png = png_argb(f, w, h);
        let im = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!((im.width(), im.height()), (w as u32, h as u32));
        // trasparente dove non c'è il mezzo, pieno dove c'è, con lo stesso colore
        for (i, p) in im.pixels().enumerate() {
            assert_eq!(p[3] == 0, f[i] == 0, "{i}");
            if f[i] != 0 {
                assert_eq!([p[0], p[1], p[2]], [(f[i] >> 16) as u8, (f[i] >> 8) as u8, f[i] as u8]);
            }
        }
        assert!(png_argb(f, w + 1, h).is_empty());
    }

    #[test]
    fn month_after_december_is_january() {
        let d = |y, m, g| chrono::NaiveDate::from_ymd_opt(y, m, g).unwrap();
        assert_eq!(month_start(d(2026, 12, 1), -1), d(2027, 1, 1));
        assert_eq!(month_start(d(2026, 12, 1), 0), d(2026, 12, 1));
        assert_eq!(month_start(d(2027, 1, 5), 1), d(2026, 12, 1));
    }

    #[test]
    fn race_positions_are_corrected_gradually_and_never_backwards() {
        let v = 1.0 / 60.0;
        // lo stato nuovo dice che è un po' indietro (pit stop arrivato in ritardo, orologio
        // stimato meglio): continua da dov'è, più piano, e recupera
        let (f, v1) = smooth_step(1.0, v, 1.0, 1.0, v, true);
        assert!((f - (1.0 + v)).abs() < 1e-9);
        assert!(v1 < v && v1 > 0.0);
        // un po' avanti: accelera
        let (_, v2) = smooth_step(1.0, v, 1.0, 1.1, v, true);
        assert!(v2 > v);
        // ai box poco dopo il punto vero: resta ferma lì
        let (f3, v3) = smooth_step(1.05, 0.0, 1.0, 1.0, 0.0, false);
        assert_eq!((f3, v3), (1.05, 0.0));
        // in ritardo di molto (app ferma a lungo): salta
        assert_eq!(smooth_step(1.0, v, 1.0, 3.0, v, true), (3.0, v));
        // in pochi passi da un secondo lo scarto si riduce a quasi niente
        let (mut f, mut vv, mut target) = (1.0, v, 0.95);
        for _ in 0..15 {
            target += v;
            (f, vv) = smooth_step(f, vv, 1.0, target, v, true);
        }
        assert!((target - f).abs() < 0.01 && (vv - v).abs() < 0.01, "scarto {}", target - f);
    }
}
