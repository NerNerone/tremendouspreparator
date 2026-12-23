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

/// Caselle delle materie per riga: due se i nomi sono lunghi, o se tre lascerebbero l'ultima da sola.
pub(super) fn subject_cols(subs: &[prep_core::model::Subject]) -> i32 {
    let long = subs.iter().any(|s| if s.short.is_empty() { &s.name } else { &s.short }.chars().count() > 12);
    if subs.len() == 4 || long { 2 } else { 3 }.min(subs.len().max(1) as i32)
}

/// «89 domande, 2 h 15 min»: totale vero della prova, `mins` a materia (`None`: senza limite).
fn total_line(n: usize, mins: Option<u32>, subjects: usize) -> String {
    let what = if n == 1 { "domanda" } else { "domande" };
    match mins {
        Some(m) => format!("{n} {what}, {}", hm(m as u64 * 60 * subjects.max(1) as u64)),
        None => format!("{n} {what}, senza limite"),
    }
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

    /// Materie, titolo della card (il totale vero) e riga sotto.
    pub(super) fn refresh_sim_hero(&self) {
        use chrono::Datelike;
        let chosen = self.sim_shape_chosen().is_some();
        let exam = &self.content.syllabus().exam;
        let rules = self.sim_rules();
        let selected = self.sim_selected();
        let today = Local::now().date_naive();
        let next =
            exam.dates.iter().filter_map(|d| NaiveDate::parse_from_str(&d.date, "%Y-%m-%d").ok()).find(|d| *d >= today);
        let untimed = self.store.settings().sim_untimed;
        let like_exam = !chosen && !untimed && exam.questions > 0;
        let have = self.sim_counts(&selected, &rules);
        let n = rules.questions;
        let what = if n == 1 { "domanda" } else { "domande" };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let subs = &self.content.syllabus().subjects;
        let label = |s: &prep_core::model::Subject| if s.short.is_empty() { s.name.clone() } else { s.short.clone() };
        st.set_sim_cols(subject_cols(subs));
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
        let mins = if untimed { None } else { Some(rules.minutes) };
        st.set_sim_hero(ss(total_line(have.iter().map(|x| x.0).sum(), mins, selected.len())));
        let when = match next {
            Some(d) if like_exam => format!("come il {} {}", d.day(), MESI_IT[d.month0() as usize]),
            None if like_exam => "come all'esame".to_string(),
            _ => String::new(),
        };
        // le materie che non arrivano al numero scelto
        let less: Vec<String> = have.iter().filter(|x| x.0 < n).map(|(k, name)| format!("{k} in {name}")).collect();
        st.set_sim_hero_sub(ss(if selected.len() > 1 {
            let each = match mins {
                Some(m) => format!("{n} {what} e {m} min a materia"),
                None => format!("{n} {what} a materia"),
            };
            let tail = if less.is_empty() { when } else { less.join(" e ") };
            if tail.is_empty() {
                each
            } else {
                format!("{each}, {tail}")
            }
        } else if have.first().is_some_and(|x| x.0 < n) {
            format!("Meno delle {n} scelte: dalle fonti accese non ce ne sono altre")
        } else {
            let mut c = when.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }));
        st.set_sim_untimed(untimed);
        st.set_sh_mine(chosen || untimed);
        st.set_sh_package(exam.questions > 0 || exam.minutes > 0);
    }

    /// Quante domande avrà davvero ogni materia con le fonti accese, con il suo nome corto.
    fn sim_counts(&self, subjects: &[String], rules: &ExamRules) -> Vec<(usize, String)> {
        subjects
            .iter()
            .map(|s| {
                let one = std::slice::from_ref(s);
                let (mcq, name) = self.sim_available(QKind::Mcq, one);
                (rules.mcq.min(mcq) + rules.fill.min(self.sim_available(QKind::Fill, one).0), name)
            })
            .collect()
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
        let Some((sid, d, untimed)) = &self.sim_shape else { return };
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
            _ if *d == package && !untimed => 0,
            (_, 0) if n > 0 => 1,
            (0, _) if n > 0 => 2,
            _ => -1,
        });
        st.set_sh_untimed(*untimed);
        st.set_sh_per(subjects.len() > 1);
        let have = self.sim_counts(&subjects, &simshape::rules(exam, Some(*d)));
        let total = total_line(have.iter().map(|x| x.0).sum(), (!untimed).then_some(d.minutes), subjects.len());
        st.set_sh_total(ss(format!("In tutto {total}")));
        st.set_sh_pass(ss(match exam.pass_for(n) {
            Some(p) if n > 0 => {
                let each = if subjects.len() > 1 { ", materia per materia" } else { "" };
                format!("Si passa con {} su {}{each}", num(p), num(n as f64 * exam.right()))
            }
            _ => String::new(),
        }));
        st.set_sh_ok(n > 0 && (*untimed || d.minutes > 0));
    }

    pub(super) fn sim_shape_show(&mut self, sid: &str) {
        let d = self.sim_shape_chosen().unwrap_or_else(|| Shape::package(&self.content.syllabus().exam));
        self.sim_shape = Some((sid.to_string(), d, self.store.settings().sim_untimed));
        self.refresh_sim_shape();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sh_open(true);
        st.set_sheet_open(true);
    }

    /// 0 risposta multipla, 1 da completare, 2 minuti, 3 limite di tempo (0/1). Zero resta ammesso mentre si scrive:
    /// «Salva» si spegne se non resta niente.
    pub(super) fn sim_shape_set(&mut self, kind: i32, v: i32) {
        if let Some((_, d, untimed)) = self.sim_shape.as_mut() {
            let v = v.max(0) as usize;
            match kind {
                0 => d.mcq = v.min(MAX_QUESTIONS),
                1 => d.fill = v.min(MAX_QUESTIONS),
                2 => d.minutes = (v as u32).min(MAX_MINUTES),
                _ => *untimed = v == 0,
            }
        }
        self.refresh_sim_shape();
    }

    /// 0 come il pacchetto, 1 solo risposta multipla, 2 solo da completare (stesso totale).
    pub(super) fn sim_shape_preset(&mut self, p: i32) {
        let package = Shape::package(&self.content.syllabus().exam);
        if let Some((_, d, untimed)) = self.sim_shape.as_mut() {
            let n = match d.questions() {
                0 => package.questions(),
                n => n.min(MAX_QUESTIONS),
            };
            match p {
                0 => (*d, *untimed) = (package, false),
                1 => (d.mcq, d.fill) = (n, 0),
                _ => (d.mcq, d.fill) = (0, n),
            }
        }
        self.refresh_sim_shape();
    }

    pub(super) fn sim_shape_close(&mut self, save: bool) {
        if let Some((_, d, untimed)) = self.sim_shape.take().filter(|_| save) {
            let syl = self.content.syllabus();
            let mut s = self.store.settings();
            s.sim_untimed = untimed;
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
