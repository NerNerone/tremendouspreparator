//! Esami dell'agenda (vedi `prep_core::agenda`): quelli col solo nome e quelli dei pacchetti
//! installati, la materia del cronometro, il foglio per crearli e cambiarli.

use super::goals::MESI_IT;
use super::*;
use crate::{AgCallVM, AgCellVM, AgExamVM, CalExamVM};
use chrono::Datelike;
use prep_core::agenda::{self, Agenda, Call, Exam, Kind};
use slint::Color;

/// Colori degli esami: leggibili come pallino su chiaro e su scuro, col testo bianco sopra.
const COLORS: [u32; 8] = [0x1565C0, 0xB3432F, 0x00796B, 0x2E7D32, 0x9A5B00, 0x7B4FB5, 0xAD1457, 0x546E7A];
/// Attività di chi non mostra il nome della materia ai compagni.
pub(super) const HIDDEN: &str = "Studio";
const WEEKDAYS: [&str; 7] = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"];

/// Esame aperto nel foglio: com'era e com'è adesso (si salva solo ciò che è cambiato).
pub(super) struct Draft {
    /// voce dell'agenda; vuota: esame nuovo
    id: String,
    orig: Exam,
    now: Exam,
    /// appello che si sta scrivendo: chiave (nuova o già presente) e dati
    call: Option<(String, Call)>,
    /// solo l'appello, dal calendario: si salva subito
    quick: bool,
    /// i giorni toccati sono la scadenza dell'iscrizione
    enroll: bool,
    /// mese mostrato (il primo giorno)
    month: NaiveDate,
}

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.strip_prefix('#')?, 16).ok().filter(|_| s.len() == 7)
}

pub(super) fn rgb(c: u32) -> Color {
    Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// «giovedì 28 gennaio» (con l'anno se non è questo).
fn long_day(d: NaiveDate, today: NaiveDate) -> String {
    let w = WEEKDAYS[d.weekday().num_days_from_monday() as usize];
    let y = if d.year() == today.year() || (d - today).num_days().abs() < 180 {
        String::new()
    } else {
        format!(" {}", d.year())
    };
    format!("{w} {} {}{y}", d.day(), MESI_IT[d.month0() as usize])
}

fn first(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

impl Ctrl {
    fn ag_today() -> NaiveDate {
        Local::now().date_naive()
    }

    /// Porta nell'agenda i pacchetti installati, con i loro appelli.
    pub(super) fn agenda_packs(&mut self) {
        let before = self.agenda.clone();
        for e in self.exams.exams.clone() {
            let id = self.agenda.ensure_pack(&e.id, &e.name);
            let color = self.free_color();
            if let Some(x) = self.agenda.exams.get_mut(&id).filter(|x| x.at == 0) {
                x.name = e.name.clone();
                if x.color.is_empty() {
                    x.color = color;
                }
            }
            if let Some(dates) = self.pack_dates(&e.id) {
                self.agenda.pack_calls(&id, &dates);
            }
        }
        if self.agenda != before {
            let _ = self.agenda.save(&self.store.base);
        }
        self.agenda_dates();
    }

    /// Gli appelli dell'esame aperto sono quelli dell'agenda (spostati o aggiunti a mano compresi):
    /// piano, simulazioni e conto dei giorni li leggono dal contenuto.
    fn agenda_dates(&mut self) {
        let Some(e) = self.agenda.exams.get(&self.ag_active()) else { return };
        let label = |c: &Call| match (&c.label, c.kind.label()) {
            (l, _) if !l.is_empty() => l.clone(),
            (_, "") => "appello".to_string(),
            (_, k) => k.to_lowercase(),
        };
        let dated = |(_, c): (&str, &Call)| c.day().map(|_| (label(c), c.date.clone()));
        let dates: Vec<prep_core::model::ExamDate> = e
            .calls()
            .into_iter()
            .filter_map(dated)
            .map(|(label, date)| prep_core::model::ExamDate { label, date })
            .collect();
        if let Some(s) = self.content.syllabus.as_mut().filter(|s| !s.is_empty()) {
            s.exam.dates = dates;
        }
    }

    /// Il primo colore che nessun esame usa ancora.
    fn free_color(&self) -> String {
        let used: Vec<u32> = self.agenda.exams.values().filter(|e| !e.gone).filter_map(|e| hex(&e.color)).collect();
        let c = COLORS.iter().find(|c| !used.contains(c)).unwrap_or(&COLORS[used.len() % COLORS.len()]);
        format!("#{c:06X}")
    }

    /// Appelli scritti in un pacchetto installato (etichetta, giorno), anche se non è quello
    /// aperto. `None`: il file non si legge, e gli appelli che ci sono non si toccano.
    fn pack_dates(&self, id: &str) -> Option<Vec<(String, String)>> {
        if id == self.exams.active && self.content.syllabus.as_ref().is_some_and(|s| !s.is_empty()) {
            return Some(self.pack_dates.clone());
        }
        let p = prep_core::exams::dir(&self.store.base, id).join("mirror").join("content").join("syllabus.json");
        let v: serde_json::Value = serde_json::from_str(&vfs::read_to_string(&p).ok()?).ok()?;
        let t = |x: &serde_json::Value, k: &str| x[k].as_str().unwrap_or_default().to_string();
        Some(v["exam"]["dates"].as_array().into_iter().flatten().map(|d| (t(d, "label"), t(d, "date"))).collect())
    }

    /// Esami da mostrare qui: quelli col solo nome e quelli dei pacchetti installati.
    pub(super) fn ag_listed(&self) -> Vec<(&str, &Exam)> {
        let here = |p: &str| p.is_empty() || self.exams.get(p).is_some();
        let mut v = self.agenda.exams();
        v.retain(|(k, e)| here(&e.pack) && (e.pack.is_empty() || self.agenda.by_pack(&e.pack) == Some(k)));
        v
    }

    pub(super) fn ag_color(&self, id: &str) -> u32 {
        self.agenda.exams.get(id).and_then(|e| hex(&e.color)).unwrap_or(COLORS[0])
    }

    /// La voce dell'esame aperto (vuota se non ce n'è uno).
    fn ag_active(&self) -> String {
        self.agenda.by_pack(&self.exams.active).unwrap_or_default().to_string()
    }

    /// La materia del cronometro quando non c'è niente di aperto: quella scelta, se no l'esame
    /// aperto, se no l'unica che c'è.
    pub(super) fn subject(&self) -> String {
        let v = self.ag_listed();
        if v.iter().any(|(k, e)| *k == self.ag_subject && e.passed.is_empty()) {
            return self.ag_subject.clone();
        }
        let a = self.ag_active();
        if !a.is_empty() {
            return a;
        }
        // senza pacchetto: quello con l'appello più vicino
        let open = || v.iter().filter(|(_, e)| e.passed.is_empty());
        let next = self.agenda.next_call(Self::ag_today()).map(|x| x.0);
        let near = open().find(|(k, _)| Some(*k) == next).or_else(|| open().next());
        near.map(|(k, _)| k.to_string()).unwrap_or_default()
    }

    /// Come si chiama per i compagni: il nome, o «Studio» se si è scelto di non mostrarlo.
    pub(super) fn subject_label(&self, id: &str) -> String {
        match self.agenda.exams.get(id) {
            Some(e) if e.show => e.name.clone(),
            Some(_) => HIDDEN.into(),
            None => self.exams.get(&self.exams.active).map(|e| e.name.clone()).unwrap_or_default(),
        }
    }

    /// Il nome della materia del cronometro, per chi studia.
    pub(super) fn subject_label_mine(&self) -> String {
        self.agenda.exams.get(&self.subject()).map(|e| e.name.clone()).unwrap_or_default()
    }

    /// Attività sullo schermo (quiz, flashcard, libro: sempre dell'esame aperto) come la vedono i
    /// compagni.
    pub(super) fn active_label(&mut self, what: String) -> String {
        let id = self.ag_active();
        let shown = self.agenda.exams.get(&id).is_none_or(|e| e.show);
        self.last_exam = id;
        if shown {
            what
        } else {
            HIDDEN.into()
        }
    }

    /// Materia del cronometro da adesso; con `whole` anche per il tempo già fatto in questa
    /// sessione. I punti non cambiano.
    pub(super) fn set_subject(&mut self, id: &str, whole: bool) {
        if !self.ag_listed().iter().any(|(k, _)| *k == id) {
            return;
        }
        let now = Self::now_secs();
        if self.study_since.is_some() && !self.study_auto {
            self.study_flush(now);
        }
        // un quiz fatto intanto resta del suo esame
        let old = self.subject_label(&self.subject());
        self.ag_subject = id.to_string();
        self.last_doing.clear();
        let mut s = self.store.settings();
        s.subject = id.to_string();
        let _ = self.store.save_settings(&s);
        if whole && self.study_log.sess.is_some() && !self.study_auto {
            let new = self.subject_label(id);
            self.study_log.sess_exam(id, &old, &new, &Local);
            let _ = self.study_log.save(&self.store.base);
        }
        self.refresh_agenda();
        self.refresh_now();
        self.group_send();
        self.refresh_group();
    }

    /// ▶ di una materia: cronometro acceso su quella, in Squadra.
    pub(super) fn subject_play(&mut self, id: &str) {
        use prep_core::group::State;
        self.set_subject(id, false);
        if self.study_state != State::Studying || self.study_auto {
            self.px_go = Some(Instant::now());
            self.study_set(State::Studying);
        }
        self.go_tab(2);
    }

    /// I nomi che non si vogliono mostrare spariscono anche dai giorni già fatti.
    fn ag_hide_names(&mut self) {
        let names: Vec<String> =
            self.agenda.exams.values().filter(|e| !e.show).map(|e| e.name.trim().to_string()).collect();
        let mut hit = false;
        for m in self.study_log.what.values_mut() {
            for n in &names {
                if let Some(v) = (n != HIDDEN).then(|| m.remove(n)).flatten() {
                    *m.entry(HIDDEN.into()).or_default() += v;
                    hit = true;
                }
            }
        }
        if names.contains(&self.last_doing) {
            self.last_doing.clear();
        }
        if hit {
            let _ = self.study_log.save(&self.store.base);
            self.hist_sent = 0;
        }
    }

    /// Salva e avvisa gli altri propri dispositivi.
    pub(super) fn agenda_saved(&mut self) {
        let _ = self.agenda.save(&self.store.base);
        if self.p2p.as_ref().is_some_and(|p| p.started) {
            self.with_engine(Sess::Sync, |e, c| e.reannounce(c));
        }
    }

    /// Come [`Ctrl::agenda_saved`], e aggiorna le pagine.
    fn agenda_changed(&mut self) {
        self.agenda_saved();
        self.ag_hide_names();
        self.agenda_dates();
        self.refresh_agenda();
        self.refresh_goals();
        self.cal_changed();
        self.refresh_now();
        self.refresh_group();
    }

    /// Agenda di un altro proprio dispositivo.
    pub(super) fn agenda_in(&mut self, other: &Agenda) {
        if self.agenda.merge(other, Self::now_secs()) {
            self.agenda_packs();
            let _ = self.agenda.save(&self.store.base);
            self.ag_hide_names();
            self.refresh_agenda();
            self.refresh_now();
            self.cal_changed();
        }
    }

    /// Elenco delle materie, testata senza pacchetto, foglio aperto.
    pub(super) fn refresh_agenda(&self) {
        let today = Self::ag_today();
        let log = self.study_log.combined();
        let mut secs = log.exam_secs(today, today);
        // la materia che sta contando: durante e dopo un quiz è quella del quiz
        let cur = match self.study_since {
            Some(_) if !self.last_doing.is_empty() && !self.last_exam.is_empty() => self.last_exam.clone(),
            _ => self.subject(),
        };
        // con il tratto ancora aperto
        if let Some(t) = self.study_since {
            *secs.entry(cur.clone()).or_default() += (Self::now_secs() - t).max(0) as u64;
        }
        let mut done: std::collections::BTreeMap<&str, u64> = Default::default();
        for (k, s) in &secs {
            *done.entry(self.agenda.resolve(k)).or_default() += s;
        }
        // prima gli appelli più vicini, in fondo quelli da decidere
        let mut list = self.ag_listed();
        list.sort_by_key(|(_, e)| e.aim(today).and_then(|(_, c)| c.day()).unwrap_or(NaiveDate::MAX));
        let light = list.iter().filter(|(_, e)| e.pack.is_empty()).count();
        let rows: Vec<AgExamVM> = list
            .iter()
            .filter(|(_, e)| e.passed.is_empty())
            .map(|(k, e)| {
                let mut info = Vec::new();
                if let Some(s) = done.get(k).filter(|s| **s >= 60) {
                    info.push(format!("{} oggi", hm(*s)));
                }
                info.push(match e.aim(today).and_then(|(_, c)| c.day()).map(|d| (d - today).num_days()) {
                    Some(0) => "appello oggi".into(),
                    Some(1) => "appello domani".into(),
                    Some(n) => format!("appello tra {n} giorni"),
                    None => "appello da decidere".into(),
                });
                AgExamVM {
                    id: ss(k),
                    name: ss(&e.name),
                    info: ss(info.join(" · ")),
                    color: rgb(self.ag_color(k)),
                    pack: !e.pack.is_empty(),
                    on: *k == cur,
                }
            })
            .collect();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_ag_light_n(light as i32);
        let title = match self.exams.get(&self.exams.active) {
            Some(e) => e.name.clone(),
            None if light > 0 => "I tuoi esami".into(),
            None => "Nessun esame".into(),
        };
        st.set_exam_name(ss(title));
        st.set_ag_subject(ss(self.agenda.exams.get(&cur).map(|e| e.name.clone()).unwrap_or_default()));
        st.set_ag_subject_color(rgb(self.ag_color(&cur)));
        // testata senza pacchetto: i giorni al prossimo appello, o il tempo di oggi
        let next = self.agenda.next_call(today).filter(|(k, _, _)| list.iter().any(|(x, _)| x == k));
        match next.and_then(|(_, e, c)| Some((e, c.day()?))) {
            Some((e, d)) => {
                let n = (d - today).num_days();
                st.set_ag_head_kicker(ss("PROSSIMO APPELLO"));
                st.set_ag_head_num(ss(if n == 0 { "Oggi".into() } else { n.to_string() }));
                st.set_ag_head_unit(ss(match n {
                    0 => "",
                    1 => "giorno",
                    _ => "giorni",
                }));
                st.set_ag_head_name(ss(&e.name));
                st.set_ag_head_sub(ss(long_day(d, today)));
            }
            None => {
                let s = log.day(today) + self.study_since.map_or(0, |t| (Self::now_secs() - t).max(0) as u64);
                st.set_ag_head_kicker(ss("STUDIO DI OGGI"));
                st.set_ag_head_num(ss(if s < 3600 {
                    format!("{}′", s / 60)
                } else {
                    format!("{}:{:02}", s / 3600, s % 3600 / 60)
                }));
                st.set_ag_head_unit(ss(""));
                st.set_ag_head_name(ss(""));
                st.set_ag_head_sub(ss(""));
            }
        }
        if let Some(m) = sync_model(st.get_ag_exams(), rows) {
            st.set_ag_exams(m);
        }
    }

    // ---------- foglio dell'esame ----------

    /// Apre il foglio: esame nuovo (`id` vuoto) o uno che c'è già.
    pub(super) fn ag_open(&mut self, id: &str) {
        let today = Self::ag_today();
        let orig = self.agenda.exams.get(id).cloned().unwrap_or_default();
        let mut now = orig.clone();
        if id.is_empty() {
            now.color = self.free_color();
        } else if now.color.is_empty() {
            now.color = format!("#{:06X}", self.ag_color(id));
        }
        let name = now.name.clone();
        let orig = Exam { color: now.color.clone(), ..orig };
        let month = first(today);
        self.ag_draft = Some(Draft { id: id.to_string(), orig, now, call: None, quick: false, enroll: false, month });
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_exam_menu(false);
        st.set_ag_name(ss(name));
        st.set_ag_open(true);
        st.set_sheet_open(true);
        self.refresh_ag_sheet();
    }

    /// Un appello dal calendario: nuovo (`call` vuoto, nel giorno `on`) o uno da cambiare, senza
    /// passare dal foglio dell'esame. Con `exam` vuoto si parte da quello aperto.
    pub(super) fn ag_quick(&mut self, exam: &str, call: &str, on: Option<NaiveDate>) {
        let ids: Vec<String> = self.ag_quick_exams().into_iter().map(|e| e.0).collect();
        let (exam, active) = (exam.to_string(), self.subject());
        let Some(id) = [exam, active].into_iter().find(|x| ids.contains(x)).or_else(|| ids.first().cloned()) else {
            return self.ag_open("");
        };
        self.ag_open(&id);
        self.ag_call(call);
        if let Some(d) = self.ag_draft.as_mut() {
            d.quick = true;
            if let (Some((_, c)), Some(on)) = (d.call.as_mut(), on) {
                c.date = key(on);
                d.month = first(on);
            }
        }
        self.refresh_ag_sheet();
    }

    /// Esami ancora da dare: (voce, nome).
    fn ag_quick_exams(&self) -> Vec<(String, String)> {
        let open = |e: &&(&str, &Exam)| e.1.passed.is_empty();
        self.ag_listed().iter().filter(open).map(|(k, e)| (k.to_string(), e.name.clone())).collect()
    }

    /// L'appello nuovo è di un altro esame: quello che si è già scritto resta.
    pub(super) fn ag_quick_exam(&mut self, id: &str) {
        self.ag_keep_time();
        let Some(call) = self.ag_draft.take().and_then(|d| d.call) else { return };
        self.ag_open(id);
        if let Some(d) = self.ag_draft.as_mut() {
            d.month = call.1.day().map_or(d.month, first);
            (d.quick, d.call) = (true, Some(call));
        }
        self.refresh_ag_sheet();
    }

    /// 0 = si sceglie il giorno dell'appello, 1 = la scadenza dell'iscrizione.
    pub(super) fn ag_field(&mut self, i: i32) {
        self.ag_keep_time();
        if let Some(d) = self.ag_draft.as_mut() {
            d.enroll = i == 1;
            let c = d.call.as_ref().map(|c| &c.1);
            let at = c.and_then(|c| if i == 1 { agenda::day(&c.enroll) } else { None }.or(c.day()));
            d.month = at.map_or(d.month, first);
        }
        self.refresh_ag_sheet();
    }

    /// L'ora scritta nel campo passa nell'appello («9», «9.30», «14:30»).
    fn ag_keep_time(&mut self) {
        let text = self.ui().global::<AppState>().get_ag_time();
        if let Some((_, c)) = self.ag_draft.as_mut().and_then(|d| d.call.as_mut()) {
            c.time = agenda::clock(&text);
        }
    }

    pub(super) fn ag_close(&mut self) {
        self.ag_draft = None;
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_ag_open(false);
        st.set_sheet_open(false);
    }

    fn refresh_ag_sheet(&self) {
        let Some(d) = &self.ag_draft else { return };
        let today = Self::ag_today();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_ag_new(d.id.is_empty());
        st.set_ag_pack(!d.now.pack.is_empty());
        st.set_ag_show(d.now.show);
        let cur = hex(&d.now.color).unwrap_or(COLORS[0]);
        st.set_ag_colors(model(COLORS.iter().map(|c| rgb(*c)).collect()));
        st.set_ag_color_i(COLORS.iter().position(|c| *c == cur).map(|i| i as i32).unwrap_or(-1));
        let calls: Vec<AgCallVM> = d
            .now
            .calls()
            .into_iter()
            .map(|(k, c)| {
                let when = c.day().map(|x| long_day(x, today)).unwrap_or_else(|| "data da decidere".into());
                let sub: Vec<&str> = [c.label.as_str(), c.kind.label()].into_iter().filter(|x| !x.is_empty()).collect();
                AgCallVM {
                    id: ss(k),
                    text: ss(when),
                    sub: ss(sub.join(" · ")),
                    past: c.day().is_some_and(|x| x < today),
                }
            })
            .collect();
        st.set_ag_calls(model(calls));
        // pacchetti a cui collegare un esame scritto a mano: quelli non ancora collegati
        let free: Vec<QzOptVM> = self
            .exams
            .exams
            .iter()
            .filter(|_| d.now.pack.is_empty() && !d.id.is_empty())
            .filter(|p| self.agenda.by_pack(&p.id).is_none_or(|k| k.starts_with("p-")))
            .map(|p| QzOptVM { id: ss(&p.id), name: ss(&p.name), ..Default::default() })
            .collect();
        st.set_ag_links(model(free));
        let Some((id, c)) = &d.call else {
            st.set_ag_call_open(false);
            return;
        };
        st.set_ag_call_new(!d.now.calls.contains_key(id));
        st.set_ag_quick(d.quick);
        let exams = self.ag_quick_exams().into_iter().map(|(k, name)| CalExamVM {
            color: rgb(self.ag_color(&k)),
            on: k == d.id,
            id: ss(k),
            name: ss(name),
        });
        st.set_ag_quick_exams(model(exams.collect()));
        st.set_ag_field(i32::from(d.enroll));
        st.set_ag_day_text(ss(c.day().map(|x| long_day(x, today)).unwrap_or_default()));
        st.set_ag_enroll(ss(agenda::day(&c.enroll).map(|x| long_day(x, today)).unwrap_or_default()));
        st.set_ag_time(ss(&c.time));
        st.set_ag_call_ok(c.day().is_some());
        st.set_ag_kind(match c.kind {
            Kind::Unset => 0,
            Kind::Written => 1,
            Kind::Oral => 2,
            Kind::Partial => 3,
        });
        st.set_ag_month(ss(format!("{} {}", MESI_IT[d.month.month0() as usize], d.month.year())));
        let start = d.month - chrono::Duration::days(d.month.weekday().num_days_from_monday() as i64);
        let cells: Vec<AgCellVM> = (0..42)
            .map(|i| start + chrono::Duration::days(i))
            .map(|x| AgCellVM {
                key: ss(key(x)),
                day: x.day() as i32,
                inside: x.month() == d.month.month(),
                today: x == today,
                past: x < today,
                sel: if d.enroll { agenda::day(&c.enroll) } else { c.day() } == Some(x),
            })
            .collect();
        st.set_ag_cells(model(cells));
        st.set_ag_call_open(true);
    }

    pub(super) fn ag_color_pick(&mut self, i: i32) {
        if let (Some(d), Some(c)) = (self.ag_draft.as_mut(), COLORS.get(i.max(0) as usize)) {
            d.now.color = format!("#{c:06X}");
        }
        self.refresh_ag_sheet();
    }

    pub(super) fn ag_show_set(&mut self, on: bool) {
        if let Some(d) = self.ag_draft.as_mut() {
            d.now.show = on;
        }
        self.refresh_ag_sheet();
    }

    /// Appello nuovo (`id` vuoto) o uno da cambiare.
    pub(super) fn ag_call(&mut self, id: &str) {
        let today = Self::ag_today();
        if let Some(d) = self.ag_draft.as_mut() {
            let c = d.now.calls.get(id).cloned().unwrap_or_default();
            d.month = first(c.day().unwrap_or(today));
            d.enroll = false;
            let id = if id.is_empty() { p2p::random_id() } else { id.to_string() };
            d.call = Some((id, c));
        }
        self.refresh_ag_sheet();
    }

    pub(super) fn ag_month(&mut self, by: i32) {
        self.ag_keep_time();
        if let Some(d) = self.ag_draft.as_mut() {
            let m = d.month.year() * 12 + d.month.month0() as i32 + by.signum();
            d.month = NaiveDate::from_ymd_opt(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, 1).unwrap_or(d.month);
        }
        self.refresh_ag_sheet();
    }

    pub(super) fn ag_pick(&mut self, day: &str) {
        self.ag_keep_time();
        if let Some(d) = self.ag_draft.as_mut().filter(|_| agenda::day(day).is_some()) {
            if let Some((_, c)) = d.call.as_mut() {
                let field = if d.enroll { &mut c.enroll } else { &mut c.date };
                // un secondo tocco sulla scadenza la toglie
                *field = if d.enroll && *field == day { String::new() } else { day.to_string() };
            }
        }
        self.refresh_ag_sheet();
    }

    pub(super) fn ag_kind(&mut self, k: i32) {
        self.ag_keep_time();
        if let Some((_, c)) = self.ag_draft.as_mut().and_then(|d| d.call.as_mut()) {
            let k = [Kind::Unset, Kind::Written, Kind::Oral, Kind::Partial][k.clamp(0, 3) as usize];
            c.kind = if c.kind == k { Kind::Unset } else { k };
        }
        self.refresh_ag_sheet();
    }

    /// Fine dell'appello: 0 annulla, 1 lo tiene, 2 lo toglie.
    pub(super) fn ag_call_end(&mut self, what: i32) {
        self.ag_keep_time();
        let quick = self.ag_draft.as_ref().is_some_and(|d| d.quick);
        if let Some(d) = self.ag_draft.as_mut() {
            if let Some((id, mut c)) = d.call.take() {
                if what == 1 {
                    c.gone = false;
                    d.now.calls.insert(id, c);
                } else if what == 2 {
                    if let Some(x) = d.now.calls.get_mut(&id) {
                        x.gone = true;
                    }
                }
            }
        }
        // dal calendario: finito qui
        match what {
            0 if quick => return self.ag_close(),
            _ if quick => return self.ag_save(false),
            _ => {}
        }
        self.refresh_ag_sheet();
    }

    /// «È questo»: l'esame scritto a mano prende il pacchetto e tiene ore e appelli.
    pub(super) fn ag_link(&mut self, pack: &str) {
        let Some(d) = self.ag_draft.as_ref().filter(|d| !d.id.is_empty()) else { return };
        let id = d.id.clone();
        self.ag_save(false);
        if self.ag_draft.is_some() {
            return;
        }
        self.agenda.link(&id, pack, Self::now_secs());
        self.agenda_packs();
        self.agenda_changed();
        self.toast("Pacchetto collegato: ore e appelli restano");
    }

    /// Salva il foglio; con `start` accende subito il cronometro.
    pub(super) fn ag_save(&mut self, start: bool) {
        let name: String = self.ui().global::<AppState>().get_ag_name().trim().chars().take(60).collect();
        if name.is_empty() {
            self.toast("Scrivi il nome dell'esame");
            return;
        }
        self.ag_keep_time();
        let Some(mut d) = self.ag_draft.take() else { return };
        // l'appello che si stava scrivendo, se ha un giorno, vale anche senza «Aggiungi»
        if let Some((id, c)) = d.call.take().filter(|(_, c)| c.day().is_some()) {
            d.now.calls.insert(id, c);
        }
        d.now.name = name;
        let id = if d.id.is_empty() { p2p::random_id() } else { d.id.clone() };
        self.agenda.edit(&id, &d.orig, &d.now, Self::now_secs());
        self.ag_close();
        self.agenda_changed();
        if start {
            self.subject_play(&id);
        } else if d.id.is_empty() {
            self.toast("Esame aggiunto");
        }
    }

    pub(super) fn ag_delete(&mut self) {
        let Some(d) = self.ag_draft.as_ref().filter(|d| !d.id.is_empty()) else { return };
        let (id, name) = (d.id.clone(), d.orig.name.clone());
        self.open_dialog(
            Dialog::RemoveSubject(id),
            &format!("Eliminare «{name}»?"),
            "Spariscono l'esame e i suoi appelli. Le ore fatte e i punti restano.",
            "Elimina",
        );
    }

    pub(super) fn ag_delete_now(&mut self, id: &str) {
        self.ag_close();
        if let Some(e) = self.agenda.exams.get_mut(id) {
            e.gone = true;
            e.at = Self::now_secs().max(e.at + 1);
        }
        if self.ag_subject == id {
            self.ag_subject.clear();
        }
        self.agenda_changed();
        self.toast("Esame eliminato");
    }
}
