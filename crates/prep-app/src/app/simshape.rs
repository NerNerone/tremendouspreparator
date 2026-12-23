//! Domande e tempo delle simulazioni: riga della card «Nuova simulazione» e foglio «Domande e
//! tempo». Di base quelli del pacchetto; a mano quante a risposta multipla, quante da completare e
//! quanti minuti, a materia. La logica è in `prep_core::simshape`.

use super::goals::MESI_IT;
use super::simsrc::it_num;
use super::*;
use prep_core::model::ExamRules;
use prep_core::simshape::{self, Shape, MAX_MINUTES, MAX_QUESTIONS};

/// 18 → «18», 5,8 → «5,8».
fn num(x: f64) -> String {
    it1(x).trim_end_matches(",0").to_string()
}

impl Ctrl {
    fn sim_shape_chosen(&self) -> Option<Shape> {
        self.store.settings().sim_shape.get(&self.content.syllabus().id).copied()
    }

    /// Regole della prossima simulazione: quelle dell'esame, con domande e minuti scelti.
    pub(super) fn sim_rules(&self) -> ExamRules {
        simshape::rules(&self.content.syllabus().exam, self.sim_shape_chosen())
    }

    /// Materie scelte per la simulazione, nell'ordine del programma. Mai nessuna: se sono tutte
    /// spente (altro esame, materia tolta dal pacchetto) valgono tutte.
    pub(super) fn sim_selected(&self) -> Vec<String> {
        let off = self.store.settings().sim_off_subjects;
        let all: Vec<String> = self.content.syllabus().subjects.iter().map(|s| s.id.clone()).collect();
        let on: Vec<String> = all.iter().filter(|s| !off.contains(s)).cloned().collect();
        if on.is_empty() {
            all
        } else {
            on
        }
    }

    /// Tocco su una materia: dentro o fuori. L'ultima rimasta non si toglie.
    pub(super) fn sim_toggle_subject(&mut self, i: usize) {
        let Some(id) = self.content.syllabus().subjects.get(i).map(|s| s.id.clone()) else { return };
        let on = self.sim_selected();
        if on.len() == 1 && on[0] == id {
            self.toast("Serve almeno una materia");
            return;
        }
        let keep = |s: &String| (*s == id) != on.contains(s);
        let mut set = self.store.settings();
        let here: Vec<String> = self.content.syllabus().subjects.iter().map(|s| s.id.clone()).collect();
        // le materie di altri esami restano come sono
        set.sim_off_subjects.retain(|s| !here.contains(s));
        set.sim_off_subjects.extend(here.iter().filter(|s| !keep(s)).cloned());
        let _ = self.store.save_settings(&set);
        self.refresh_sim_shape();
        self.refresh_sim_w();
    }

    /// «Chimica + Fisica»: nomi corti se sono più d'una.
    pub(super) fn subject_names(&self, ids: &[String]) -> String {
        let name = |s: &prep_core::model::Subject| {
            if ids.len() > 1 && !s.short.is_empty() {
                s.short.clone()
            } else {
                s.name.clone()
            }
        };
        ids.iter().filter_map(|id| self.content.subject(id)).map(name).collect::<Vec<_>>().join(" + ")
    }

    /// Prove ufficiali con domande nelle materie scelte.
    fn refresh_sim_officials(&self, selected: &[String]) {
        let syl = self.content.syllabus();
        let whole = selected.len() == syl.subjects.len();
        let all: Vec<QzOptVM> = syl
            .official
            .iter()
            .filter_map(|t| {
                let count = |s: &String| {
                    let prefix = format!("{s}-{}-", t.tag);
                    self.content.questions.iter().filter(|q| q.id.starts_with(&prefix)).count()
                };
                let per: Vec<(String, usize)> =
                    selected.iter().map(|s| (s.clone(), count(s))).filter(|x| x.1 > 0).collect();
                let n: usize = per.iter().map(|x| x.1).sum();
                let min = syl.exam.minutes;
                let time = if per.len() > 1 { format!("{} × {min} min", per.len()) } else { format!("{min} min") };
                let names: Vec<String> = per.into_iter().map(|x| x.0).collect();
                let who = if whole { String::new() } else { format!("{} · ", self.subject_names(&names)) };
                (n > 0).then(|| QzOptVM {
                    id: ss(&t.tag),
                    name: ss(&t.label),
                    group: ss(format!("{who}{n} domande vere · {time}")),
                    count: n as i32,
                    ..Default::default()
                })
            })
            .collect();
        self.ui().global::<AppState>().set_sim_officials(model(all));
    }

    /// Materie, titolo della card, etichetta del tempo e riga «Domande e tempo».
    pub(super) fn refresh_sim_hero(&self) {
        use chrono::Datelike;
        let chosen = self.sim_shape_chosen().is_some();
        let exam = &self.content.syllabus().exam;
        let rules = self.sim_rules();
        let selected = self.sim_selected();
        let per = if selected.len() > 1 { " a materia" } else { "" };
        let today = Local::now().date_naive();
        let next =
            exam.dates.iter().filter_map(|d| NaiveDate::parse_from_str(&d.date, "%Y-%m-%d").ok()).find(|d| *d >= today);
        let like_exam = !chosen && exam.questions > 0;
        let n = rules.questions;
        let what = if n == 1 { "domanda" } else { "domande" };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let subs = &self.content.syllabus().subjects;
        let label = |s: &prep_core::model::Subject| if s.short.is_empty() { s.name.clone() } else { s.short.clone() };
        // due per riga se i nomi sono lunghi, o se tre lascerebbero l'ultima da sola
        let long = subs.iter().any(|s| label(s).chars().count() > 12);
        st.set_sim_cols(if subs.len() == 4 || long { 2 } else { 3 }.min(subs.len().max(1) as i32));
        st.set_sim_subs(model(
            subs.iter()
                .map(|s| QzOptVM {
                    id: ss(&s.id),
                    name: ss(label(s)),
                    sel: selected.contains(&s.id),
                    ..Default::default()
                })
                .collect::<Vec<_>>(),
        ));
        st.set_sim_sid(ss(if selected.len() == subs.len() { String::new() } else { selected.join(",") }));
        self.refresh_sim_officials(&selected);
        st.set_sim_hero(ss(match next {
            Some(d) if like_exam => format!("{n} {what}{per}, come il {} {}", d.day(), MESI_IT[d.month0() as usize]),
            None if like_exam => format!("{n} {what}{per}, come all'esame"),
            _ => format!("{n} {what}{per}"),
        }));
        st.set_sim_timed_label(ss(if !chosen && exam.minutes > 0 {
            format!("Tempo come all'esame ({} min{per})", rules.minutes)
        } else {
            format!("Tempo: {} min{per}", rules.minutes)
        }));
        st.set_sh_label(ss(format!("{n} {what} · {} min", rules.minutes)));
        let mut parts = Vec::new();
        if rules.mcq > 0 {
            parts.push(format!("{} a risposta multipla", rules.mcq));
        }
        if rules.fill > 0 {
            parts.push(format!("{} da completare", rules.fill));
        }
        st.set_sh_sub(ss(parts.join(" + ")));
    }

    /// Quante domande di un tipo ci sono, nella materia che ne ha meno (con il suo nome).
    fn sim_available(&self, kind: QKind, subjects: &[String]) -> (usize, String) {
        let any = self.store.settings().sim_fill_others;
        let off = self.sim_off_now();
        subjects
            .iter()
            .filter_map(|s| self.content.subject(s))
            .map(|s| {
                let n = s
                    .units
                    .iter()
                    .flat_map(|u| self.content.questions_in_unit(u))
                    .filter(|q| q.kind == kind && (any || !off.contains(&q.source_group())))
                    .count();
                (n, if s.short.is_empty() { s.name.clone() } else { s.short.clone() })
            })
            .min_by_key(|x| x.0)
            .unwrap_or_default()
    }

    /// La card e, se aperto, il foglio.
    pub(super) fn refresh_sim_shape(&self) {
        self.refresh_sim_hero();
        let Some((sid, d)) = &self.sim_shape else { return };
        let subjects = self.sim_subjects(sid);
        let exam = &self.content.syllabus().exam;
        let package = Shape::package(exam);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let row = |kind: QKind, n: usize| {
            let (have, name) = self.sim_available(kind, &subjects);
            let short = n > have;
            let text = match (have, subjects.len() > 1) {
                (_, true) if short => format!("solo {} in {name}", it_num(have)),
                (_, false) if short => format!("solo {} disponibili", it_num(have)),
                (_, true) => String::new(),
                (_, false) => format!("{} disponibili", it_num(have)),
            };
            (ss(text), short)
        };
        let (mcq_sub, mcq_short) = row(QKind::Mcq, d.mcq);
        let (fill_sub, fill_short) = row(QKind::Fill, d.fill);
        st.set_sh_mcq(d.mcq as i32);
        st.set_sh_mcq_sub(mcq_sub);
        st.set_sh_mcq_short(mcq_short);
        st.set_sh_fill(d.fill as i32);
        st.set_sh_fill_sub(fill_sub);
        st.set_sh_fill_short(fill_short);
        st.set_sh_minutes(d.minutes as i32);
        let n = d.questions();
        st.set_sh_minutes_sub(ss(if n > 0 && d.minutes > 0 {
            format!("{} a domanda", mmss(d.minutes as f64 * 60.0 / n as f64))
        } else {
            String::new()
        }));
        st.set_sh_preset(match (d.mcq, d.fill) {
            _ if *d == package => 0,
            (_, 0) if n > 0 => 1,
            (0, _) if n > 0 => 2,
            _ => -1,
        });
        st.set_sh_package(exam.questions > 0 || exam.minutes > 0);
        st.set_sh_per(subjects.len() > 1);
        st.set_sh_total(ss(match exam.pass_for(n) {
            Some(p) if n > 0 => {
                format!("{n} domande · si passa con {} punti su {}", num(p), num(n as f64 * exam.right()))
            }
            _ => format!("{n} domande"),
        }));
        st.set_sh_ok(n > 0 && d.minutes > 0);
    }

    pub(super) fn sim_shape_show(&mut self, sid: &str) {
        let d = self.sim_shape_chosen().unwrap_or_else(|| Shape::package(&self.content.syllabus().exam));
        self.sim_shape = Some((sid.to_string(), d));
        self.refresh_sim_shape();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sh_open(true);
        st.set_sheet_open(true);
    }

    /// 0 risposta multipla, 1 da completare, 2 minuti. Zero resta ammesso mentre si scrive:
    /// «Salva» si spegne se non resta niente.
    pub(super) fn sim_shape_set(&mut self, kind: i32, v: i32) {
        if let Some((_, d)) = self.sim_shape.as_mut() {
            let v = v.max(0) as usize;
            match kind {
                0 => d.mcq = v.min(MAX_QUESTIONS),
                1 => d.fill = v.min(MAX_QUESTIONS),
                _ => d.minutes = (v as u32).min(MAX_MINUTES),
            }
        }
        self.refresh_sim_shape();
    }

    /// 0 come il pacchetto, 1 solo risposta multipla, 2 solo da completare (stesso totale).
    pub(super) fn sim_shape_preset(&mut self, p: i32) {
        let package = Shape::package(&self.content.syllabus().exam);
        if let Some((_, d)) = self.sim_shape.as_mut() {
            let n = match d.questions() {
                0 => package.questions(),
                n => n.min(MAX_QUESTIONS),
            };
            match p {
                0 => *d = package,
                1 => (d.mcq, d.fill) = (n, 0),
                _ => (d.mcq, d.fill) = (0, n),
            }
        }
        self.refresh_sim_shape();
    }

    pub(super) fn sim_shape_close(&mut self, save: bool) {
        if let Some((_, d)) = self.sim_shape.take().filter(|_| save) {
            let syl = self.content.syllabus();
            let mut s = self.store.settings();
            // uguale al pacchetto: niente da ricordare, si segue il pacchetto
            if d.valid() == Shape::package(&syl.exam) {
                s.sim_shape.remove(&syl.id);
            } else {
                s.sim_shape.insert(syl.id.clone(), d.valid());
            }
            if self.store.save_settings(&s).is_err() {
                self.toast("Scelta non salvata: controlla lo spazio libero");
            }
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sh_open(false);
        st.set_sheet_open(false);
        self.refresh_sim_shape();
        self.refresh_sim_src();
        self.refresh_sim_w();
    }
}
