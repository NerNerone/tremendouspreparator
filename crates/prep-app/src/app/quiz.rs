//! Quiz e simulazioni: svolgimento, correzione, pausa e ripresa, segnalazioni.

use super::*;

/// Quiz da iniziare, in attesa di sapere che fare di quello in pausa.
#[derive(Clone)]
pub(super) struct NextQuiz {
    kind: SessionKind,
    ids: Vec<String>,
    title: String,
    subject: Option<String>,
    unit: Option<String>,
    weights: BTreeMap<String, prep_core::simweights::Weights>,
    minutes: Option<u64>,
}

impl SavedQuiz {
    /// Risposte in ballo chiudendolo: quelle confermate, in una simulazione quelle date.
    fn to_lose(&self) -> usize {
        if self.kind == SessionKind::Exam {
            self.given.iter().filter(|g| g.is_some()).count()
        } else {
            self.checked.iter().filter(|c| **c).count()
        }
    }
}

/// Due tocchi più vicini di così sono uno solo.
const DOUBLE_TAP: Duration = Duration::from_millis(400);

/// «1 risposta confermata», «3 risposte confermate».
fn risposte(n: usize, una: &str, tante: &str) -> String {
    if n == 1 {
        format!("1 risposta {una}")
    } else {
        format!("{n} risposte {tante}")
    }
}

impl Ctrl {
    // ---------- pausa / ripresa ----------

    pub(super) fn saved_quiz_path(&self) -> PathBuf {
        self.store.root.join("quiz_in_corso.json")
    }

    pub(super) fn autosave_quiz(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        let now = Instant::now();
        // tempo della domanda corrente fino a ora, senza "consumarlo"
        let (secs0, read0) = (q.secs.clone(), q.read_secs.clone());
        q.add_time(q.idx, now.duration_since(q.shown_at).as_secs_f64());
        let secs = std::mem::replace(&mut q.secs, secs0);
        let read_secs = std::mem::replace(&mut q.read_secs, read0);
        let saved = SavedQuiz {
            kind: q.kind,
            subject: q.subject.clone(),
            unit: q.unit.clone(),
            title: q.title.clone(),
            ids: q.questions.iter().map(|x| x.id.clone()).collect(),
            given: q.given.iter().map(encode_given).collect(),
            unsure: q.unsure.clone(),
            checked: q.checked.clone(),
            secs,
            idx: q.idx,
            started: q.started,
            remaining_secs: q.deadline.map(|d| d.saturating_duration_since(now).as_secs()),
            saved_at: Utc::now(),
            perm: q.perm.clone(),
            weights: q.weights.clone(),
            ans_secs: Vec::new(),
            read_secs,
            dontknow: q.dontknow.clone(),
            why: q.why.clone(),
            typo: q.typo.clone(),
            term: q.term.clone(),
            hurried: q.hurried.clone(),
            minutes: q.minutes,
            instant: q.instant,
            far: q.far,
        };
        if let Ok(j) = serde_json::to_string(&saved) {
            if vfs::write(&self.saved_quiz_path(), j.as_bytes()).is_err() {
                self.toast("Quiz non salvato: controlla lo spazio libero");
            }
        }
        self.write_reminder();
    }

    pub(super) fn load_saved_quiz(&self) -> Option<SavedQuiz> {
        let t = vfs::read_to_string(&self.saved_quiz_path()).ok()?;
        serde_json::from_str(&t).ok()
    }

    pub(super) fn clear_saved_quiz(&mut self) {
        let _ = vfs::remove_file(&self.saved_quiz_path());
        self.write_reminder();
    }

    pub(super) fn pause_quiz(&mut self) {
        self.evening_drop();
        if self.quiz.is_none() {
            return;
        }
        self.close_dialog();
        self.contest_flush();
        self.autosave_quiz();
        self.quiz = None;
        self.tick.stop();
        self.refresh_home();
        let back = self.session_end_page();
        self.set_page(back);
    }

    /// L'app passa in secondo piano durante un quiz: pausa automatica (si riprende dalla barra
    /// della sessione). Solo su Android: sul computer una finestra perde il fuoco di continuo.
    pub(super) fn app_hidden(&mut self) {
        if cfg!(target_os = "android") {
            self.read_hidden = true;
            self.reading_flush();
            self.auto_end(Self::now_secs());
        }
        if cfg!(target_os = "android") && self.quiz.is_some() {
            self.pause_quiz();
        }
    }

    pub(super) fn resume_quiz(&mut self) {
        let Some(sq) = self.load_saved_quiz() else {
            self.refresh_home();
            return;
        };
        let mut questions = Vec::new();
        let mut given = Vec::new();
        let mut unsure = Vec::new();
        let mut checked = Vec::new();
        let mut secs = Vec::new();
        let mut read_secs = Vec::new();
        let mut hurried = Vec::new();
        let exam_mode = sq.kind == SessionKind::Exam && !sq.instant;
        let mut dontknow = Vec::new();
        let mut why = Vec::new();
        let mut typo = Vec::new();
        let mut term = Vec::new();
        let (mut idx, mut far) = (0, 0);
        for (k, id) in sq.ids.iter().enumerate() {
            if let Some(q) = self.content.question(id) {
                if k == sq.idx {
                    idx = questions.len();
                }
                if k <= sq.far {
                    far = questions.len();
                }
                questions.push(q.clone());
                given.push(decode_given(&sq.given[k]));
                unsure.push(sq.unsure[k]);
                checked.push(sq.checked[k]);
                // salvataggi vecchi: `secs` comprendeva la lettura, `ans_secs` era fino alla conferma
                match sq.ans_secs.get(k) {
                    Some(&a) if sq.read_secs.is_empty() && sq.checked[k] && !exam_mode => {
                        secs.push(a.min(sq.secs[k]));
                        read_secs.push((sq.secs[k] - a).clamp(0.0, READ_CAP));
                    }
                    _ => {
                        secs.push(sq.secs[k]);
                        read_secs.push(sq.read_secs.get(k).copied().unwrap_or(0.0));
                    }
                }
                dontknow.push(sq.dontknow.get(k).copied().unwrap_or(false));
                why.push(sq.why.get(k).cloned().flatten());
                typo.push(sq.typo.get(k).copied().unwrap_or(false));
                term.push(sq.term.get(k).copied().unwrap_or(false));
                hurried.push(sq.hurried.get(k).copied().unwrap_or(false));
            }
        }
        if questions.is_empty() {
            self.clear_saved_quiz();
            self.refresh_home();
            self.toast("Le domande del quiz in pausa non ci sono più");
            return;
        }
        let perm: Vec<Vec<usize>> = questions
            .iter()
            .enumerate()
            .map(|(i, q)| match sq.perm.get(i) {
                Some(p) if p.len() == q.options.len() => p.clone(),
                _ => (0..q.options.len()).collect(),
            })
            .collect();
        // ritmo: si rifà con le risposte già date, nell'ordine
        let mut pace = prep_core::pace::Pace::default();
        for (k, q) in questions.iter().enumerate() {
            if checked[k] && sq.kind != SessionKind::Exam {
                pace.push(!is_correct(q, &given[k]), !dontknow[k] && prep_core::pace::rushed(q, secs[k]));
            }
        }
        self.quiz = Some(Quiz {
            kind: sq.kind,
            subject: sq.subject,
            unit: sq.unit,
            title: sq.title,
            questions,
            perm,
            given,
            unsure,
            checked,
            secs,
            idx,
            far: far.max(idx),
            started: sq.started,
            shown_at: Instant::now(),
            deadline: sq.remaining_secs.map(|r| Instant::now() + Duration::from_secs(r)),
            weights: sq.weights,
            read_secs,
            pace,
            banner: None,
            easier: None,
            next_at: None,
            next_len: 0.0,
            hurried,
            minutes: sq.minutes,
            typo_warn: vec![None; dontknow.len()],
            dontknow,
            why,
            typo,
            term,
            instant: sq.instant && sq.kind == SessionKind::Exam,
            contest: None,
        });
        self.tick.start(TimerMode::Repeated, Duration::from_millis(500), || {
            with_ctrl(|c| c.on_tick());
        });
        self.render_question();
        self.set_page(P_QUIZ);
    }

    /// ✕ sul quiz in pausa: se ci sono risposte prima si conferma.
    pub(super) fn discard_paused(&mut self) {
        let Some(sq) = self.load_saved_quiz() else {
            self.refresh_home();
            return;
        };
        let n = sq.to_lose();
        if n == 0 {
            self.clear_saved_quiz();
            self.refresh_home();
        } else if sq.kind == SessionKind::Exam {
            self.open_dialog(
                Dialog::DropPaused,
                "Eliminare la simulazione in pausa?",
                if n == 1 { "La risposta data non viene salvata." } else { "Le risposte date non vengono salvate." },
                "Elimina la prova",
            );
        } else {
            self.open_dialog(
                Dialog::DropPaused,
                "Chiudere il quiz in pausa?",
                &format!("Resta nei risultati: {}.", risposte(n, "confermata", "confermate")),
                "Termina e salva",
            );
        }
    }

    /// Chiude il quiz in pausa: le risposte confermate restano, una simulazione si elimina.
    pub(super) fn close_paused(&mut self) {
        if self.load_saved_quiz().is_some_and(|q| q.kind != SessionKind::Exam) {
            self.resume_quiz();
            if self.quiz.is_some() {
                self.finish_quiz();
                return;
            }
        }
        self.clear_saved_quiz();
        self.refresh_home();
    }

    /// Un quiz nuovo al posto di quello in pausa.
    pub(super) fn replace_paused(&mut self, n: NextQuiz) {
        self.close_paused();
        self.clear_saved_quiz();
        self.next_weights = n.weights;
        self.exam_minutes = n.minutes;
        self.start_quiz(n.kind, n.ids, n.title, n.subject, n.unit);
    }

    pub(super) fn refresh_paused(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        match (self.quiz.is_none(), self.load_saved_quiz()) {
            (true, Some(sq)) => {
                let answered = sq.given.iter().filter(|g| g.is_some()).count();
                let mut info = format!(
                    "Domanda {} di {} · {} · in pausa dal {}",
                    sq.idx + 1,
                    sq.ids.len(),
                    risposte(answered, "data", "date"),
                    sq.saved_at.with_timezone(&Local).format("%d/%m %H:%M")
                );
                if let Some(r) = sq.remaining_secs {
                    info.push_str(&format!(" · {}:{:02} rimanenti", r / 60, r % 60));
                }
                st.set_paused_title(ss(&sq.title));
                st.set_paused_info(ss(info));
                st.set_paused_n((sq.idx + 1) as i32);
                st.set_paused_total(sq.ids.len() as i32);
                st.set_paused_frac(answered as f32 / sq.ids.len().max(1) as f32);
                let mut short = format!("{} di {} · {}", sq.idx + 1, sq.ids.len(), risposte(answered, "data", "date"));
                if let Some(r) = sq.remaining_secs {
                    short.push_str(&format!(" · {}:{:02}", r / 60, r % 60));
                }
                st.set_paused_short(ss(short));
                let card = format!("{} di {}", sq.idx + 1, sq.ids.len());
                st.set_paused_card(ss(match sq.remaining_secs {
                    Some(r) => format!("{card} · {}:{:02}", r / 60, r % 60),
                    None => format!("Quiz · {card}"),
                }));
            }
            _ => {
                st.set_paused_title(ss(""));
                st.set_paused_info(ss(""));
                st.set_paused_short(ss(""));
            }
        }
    }

    // ---------- quiz ----------

    pub(super) fn scope_of(kind: &str, id: &str) -> Scope {
        match kind {
            "subject" => Scope::Subject(id.into()),
            "unit" => Scope::Unit(id.into()),
            "topic" => Scope::Topic(id.into()),
            _ => Scope::All,
        }
    }

    /// Simulazione dalla pagina «Simulazioni»: una materia, più materie o tutte (`sid`
    /// vuoto) una dopo l'altra, con il tempo di tutte; `timed` falso = senza limite di tempo.
    pub(super) fn start_sim(&mut self, sid: &str, timed: bool) {
        // domande e minuti del pacchetto o scelti a mano (simshape.rs)
        let rules = self.sim_rules();
        let subjects = self.sim_subjects(sid);
        let mut ids: Vec<String> = Vec::new();
        let mut short = false;
        let mut weights = BTreeMap::new();
        for s in &subjects {
            // solo dalle fonti scelte nel foglio «Fonti», con il peso delle unità scelto (simsrc.rs)
            let (v, w) = self.sim_pick(s);
            short |= v.len() < rules.questions;
            ids.extend(v);
            if let Some(w) = w {
                weights.insert(s.clone(), w);
            }
        }
        if short {
            self.toast(format!(
                "Prova più corta: {} domande invece di {}",
                ids.len(),
                rules.questions * subjects.len()
            ));
        }
        let title = if sid.is_empty() { "Simulazione completa".to_string() } else { self.subject_names(&subjects) };
        self.exam_minutes = Some(if timed { rules.minutes as u64 * subjects.len().max(1) as u64 } else { 0 });
        let subject = (!sid.is_empty() && subjects.len() == 1).then(|| subjects[0].clone());
        self.next_weights = weights;
        self.start_quiz(SessionKind::Exam, ids, title, subject, None);
        self.exam_minutes = None;
        self.next_weights.clear();
    }

    pub(super) fn start_quiz(
        &mut self,
        kind: SessionKind,
        ids: Vec<String>,
        title: String,
        subject: Option<String>,
        unit: Option<String>,
    ) {
        if ids.is_empty() {
            self.toast("Nessuna domanda qui");
            return;
        }
        if let Some(sq) = self.load_saved_quiz() {
            let n = sq.to_lose();
            if n > 0 {
                let exam = sq.kind == SessionKind::Exam;
                let text = if exam {
                    format!(
                        "«{}»: iniziando questo la simulazione si elimina ({}).",
                        sq.title,
                        risposte(n, "data", "date")
                    )
                } else {
                    format!(
                        "«{}»: iniziando questo si chiude e si salva ({}).",
                        sq.title,
                        risposte(n, "confermata", "confermate")
                    )
                };
                let next = NextQuiz {
                    kind,
                    ids,
                    title,
                    subject,
                    unit,
                    weights: std::mem::take(&mut self.next_weights),
                    minutes: self.exam_minutes.take(),
                };
                self.open_dialog(
                    Dialog::ReplacePaused(Box::new(next)),
                    if exam { "Hai una simulazione in pausa" } else { "Hai un quiz in pausa" },
                    &text,
                    "Inizia questo",
                );
                self.ui().global::<AppState>().set_dialog_alt(ss("Riprendi quello in pausa"));
                return;
            }
            self.clear_saved_quiz();
        }
        let questions: Vec<Question> = ids.iter().filter_map(|id| self.content.question(id).cloned()).collect();
        let n = questions.len();
        let minutes = self.exam_minutes.take().unwrap_or(self.content.syllabus().exam.minutes as u64);
        let deadline =
            (kind == SessionKind::Exam && minutes > 0).then(|| Instant::now() + Duration::from_secs(minutes * 60));
        // opzioni mescolate a ogni presentazione: la risposta giusta non è mai "sempre la A"
        let perm = questions.iter().map(|q| prep_core::model::display_order(&q.options)).collect();
        self.quiz = Some(Quiz {
            kind,
            subject,
            unit,
            title,
            questions,
            perm,
            given: vec![Given::None; n],
            unsure: vec![false; n],
            checked: vec![false; n],
            secs: vec![0.0; n],
            idx: 0,
            far: 0,
            started: Utc::now(),
            shown_at: Instant::now(),
            deadline,
            weights: std::mem::take(&mut self.next_weights),
            read_secs: vec![0.0; n],
            pace: Default::default(),
            banner: None,
            easier: None,
            next_at: None,
            next_len: 0.0,
            hurried: vec![false; n],
            minutes: (kind == SessionKind::Exam).then_some(minutes as u32),
            dontknow: vec![false; n],
            why: vec![None; n],
            instant: kind == SessionKind::Exam && self.store.settings().sim_instant,
            typo_warn: vec![None; n],
            typo: vec![false; n],
            term: vec![false; n],
            contest: None,
        });
        // cronometro: per domanda in tutte le modalità, tempo residuo in simulazione
        self.tick.start(TimerMode::Repeated, Duration::from_millis(500), || {
            with_ctrl(|c| c.on_tick());
        });
        self.render_question();
        self.set_page(P_QUIZ);
    }

    pub(super) fn on_tick(&mut self) {
        if self.quiz.is_none() {
            self.tick.stop();
            return;
        }
        self.update_elapsed();
        self.update_next_wait();
        if self.last_save.elapsed() > Duration::from_secs(10) {
            self.autosave_quiz();
            self.last_save = Instant::now();
        }
        let Some(q) = &self.quiz else { return };
        let Some(dl) = q.deadline else { return };
        let left = dl.saturating_duration_since(Instant::now()).as_secs();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_time_left(ss(format!("{:02}:{:02}", left / 60, left % 60)));
        // ultimi 5 minuti; nelle prove corte l'ultimo quinto
        let total = q.minutes.map_or(u64::MAX, |m| m as u64 * 60);
        st.set_time_warning(left < (total / 5).min(300));
        if left == 0 {
            self.tick.stop();
            self.close_dialog();
            self.finish_quiz();
            self.toast("Tempo scaduto: simulazione consegnata");
        }
    }

    /// tempo trascorso sulla domanda corrente (fermo dopo la conferma in allenamento)
    pub(super) fn update_elapsed(&mut self) {
        let Some(q) = &self.quiz else { return };
        let i = q.idx;
        let running = q.is_exam() || !q.checked[i];
        let secs = q.secs[i] + if running { Instant::now().duration_since(q.shown_at).as_secs_f64() } else { 0.0 };
        let pace = exam_pace(self.content.syllabus().exam.minutes, self.content.syllabus().exam.questions);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_q_elapsed(ss(mmss(secs)));
        st.set_q_slow(secs > pace);
    }

    /// Conto alla rovescia su «Avanti» dopo un errore (0 = finito); premerlo prima salta la
    /// spiegazione.
    fn update_next_wait(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        let secs = q.next_at.map_or(0.0, |t| t.saturating_duration_since(Instant::now()).as_secs_f64());
        if secs == 0.0 {
            q.next_at = None;
        }
        let frac = if q.next_len > 0.0 { (secs / q.next_len).min(1.0) } else { 0.0 };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_q_next_wait(secs.ceil() as i32);
        st.set_q_next_frac(frac as f32);
    }

    pub(super) fn render_question(&mut self) {
        let Some(q) = &self.quiz else { return };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let i = q.idx;
        let question = &q.questions[i];
        let exam = q.is_exam();
        let answered = q.checked[i] && !exam;
        st.set_q_countdown(q.instant && q.deadline.is_some());
        st.set_quiz_mode(match q.kind {
            SessionKind::Exam if q.instant => 0,
            SessionKind::Exam => 1,
            SessionKind::Review => 2,
            SessionKind::Drill => 3,
            _ => 0,
        });
        st.set_quiz_title(ss(&q.title));
        st.set_q_index(i as i32);
        // in simulazione la griglia salta avanti e indietro: la linea segue la domanda aperta
        st.set_q_far(if exam { i } else { q.far } as i32);
        st.set_q_total(q.questions.len() as i32);
        st.set_q_text(tx(&question.text));
        let fig = self.figure_image(&question.figure);
        st.set_q_has_figure(fig.is_some());
        st.set_q_figure(fig.unwrap_or_default());
        st.set_q_figure_alt(tx(&question.figure_alt));
        // formulario a portata di mano negli allenamenti e nei ripassi, non nelle simulazioni
        let form = !matches!(q.kind, SessionKind::Exam) && self.formulario_kind(&question.topic) > 0;
        st.set_q_form(form);
        st.set_q_form_weak(form && self.topic_mastery(&question.topic) < prep_core::select::FIRST_PASS_BELOW);
        st.set_q_topic(ss(self.where_of(&question.topic)));
        let subject = self
            .content
            .syllabus()
            .subjects
            .iter()
            .position(|s| s.units.iter().any(|u| u.topics.iter().any(|t| t.id == question.topic)));
        st.set_q_subject(subject.map_or(-1, |i| i as i32));
        st.set_q_is_mcq(question.kind == QKind::Mcq);
        let correct = is_correct(question, &q.given[i]);
        let perm = &q.perm[i];
        // dopo la risposta la spiegazione va dentro i riquadri: perché è giusta / perché no
        let (general, notes) = prep_core::model::option_notes(&question.explanation, &question.options);
        let general = prep_core::model::remap_letters(&general, perm);
        let trivial = general.starts_with("Risposta corretta: «");
        let inline = answered && question.kind == QKind::Mcq;
        let opts: Vec<OptionVM> = perm
            .iter()
            .enumerate()
            .filter_map(|(d, &k)| question.options.get(k).map(|o| (d, k, o)))
            .map(|(d, k, o)| {
                let selected = q.given[i] == Given::Option(k);
                let state = if answered {
                    if question.answer == Some(k) {
                        2
                    } else if selected {
                        3
                    } else {
                        4
                    }
                } else if selected {
                    1
                } else {
                    0
                };
                let note = if !inline {
                    String::new()
                } else if question.answer == Some(k) {
                    if trivial {
                        String::new()
                    } else {
                        general.clone()
                    }
                } else {
                    prep_core::model::remap_letters(notes.get(k).map(|x| x.as_str()).unwrap_or(""), perm)
                };
                OptionVM { letter: ss(prep_core::model::letter(d).to_string()), text: tx(o), state, note: tx(&note) }
            })
            .collect();
        st.set_q_options(model(opts));
        st.set_q_fill(ss(match &q.given[i] {
            Given::Text(t) => t.clone(),
            _ => String::new(),
        }));
        st.set_q_unsure(q.unsure[i]);
        st.set_q_answered(answered);
        st.set_q_correct(correct);
        st.set_q_dontknow(answered && q.dontknow[i]);
        // perché hai sbagliato: solo allenamento e ripasso, non per «Non lo so» (è già una lacuna)
        st.set_q_why_shown(answered && !correct && !q.dontknow[i] && !q.is_sim() && q.kind != SessionKind::Drill);
        // «Aggiungi ai termini»: completamenti a parole, anche giusti, fuori dalle simulazioni
        let word_fill = question.kind == QKind::Fill && question.numeric.is_none();
        st.set_q_term_shown(answered && word_fill && !q.is_sim() && q.kind != SessionKind::Drill);
        st.set_q_term(q.term.get(i).copied().unwrap_or(false));
        st.set_q_why(
            q.why[i]
                .as_deref()
                .and_then(|w| prep_core::session::WHY.iter().position(|(id, _)| *id == w))
                .map_or(-1, |k| k as i32),
        );
        let typed = match &q.given[i] {
            Given::Text(t) => t.trim(),
            _ => "",
        };
        // già respinta al controllo: non si contesta all'infinito
        let no = answered && !correct && self.rejected.accepts(&question.id, typed);
        st.set_q_contest_no(no);
        st.set_q_can_contest(
            answered && !correct && !no && prep_core::contest::can_contest(&self.content, &question.id, typed),
        );
        st.set_q_contest_undo(answered && q.contest.is_some());
        st.set_q_contested(answered && correct && (q.contest.is_some() || self.accepted.accepts(&question.id, typed)));
        let correct_text = match (question.kind, question.answer) {
            (QKind::Mcq, Some(a)) => match perm.iter().position(|&k| k == a) {
                Some(d) => format!(
                    "{}) {}",
                    prep_core::model::letter(d),
                    question.options.get(a).map(|x| x.as_str()).unwrap_or("")
                ),
                None => question.correct_text(),
            },
            _ => question.correct_text(),
        };
        st.set_q_correct_text(tx(&correct_text));
        st.set_q_explanation(tx(&if inline {
            String::new()
        } else {
            prep_core::model::remap_explanation(&question.explanation, perm, &question.options)
        }));
        // «libro:percorso#sezione» è già nel riquadro «Se vuoi approfondire»: il percorso grezzo no
        st.set_q_source(ss(if question.source.starts_with("libro:") { "" } else { question.source.as_str() }));
        st.set_q_ref(ss(self
            .content
            .resolve_ref(question.book_ref.as_ref(), &question.topic)
            .map(|r| self.content.ref_label(&r))
            .unwrap_or_default()));
        // avviso di refuso: «Conferma» spenta finché la risposta non è riscritta
        let warned = q.typo_warn[i].as_ref().filter(|_| !answered);
        let same = warned.is_some_and(|(w, _)| {
            matches!(&q.given[i], Given::Text(t) if prep_core::answer::normalize(t) == prep_core::answer::normalize(w))
        });
        st.set_q_can_confirm(!q.given[i].is_none() && !same);
        st.set_q_typo(warned.is_some());
        st.set_q_typo_msg(ss(warned.map_or_else(String::new, |(w, right)| {
            let pen = self.content.syllabus().exam.wrong;
            let at_exam = if pen < 0.0 {
                format!("all'esame vale {}", format!("{pen}").replace('.', ",").replace('-', "−"))
            } else {
                "all'esame sarebbe sbagliata".to_string()
            };
            format!("Hai scritto «{}» invece di «{right}» ({at_exam}). Riscrivila corretta per continuare.", w.trim())
        })));
        st.set_q_typo_fixed(answered && q.typo[i] && correct);
        st.set_q_rush(ss(match &q.banner {
            // (non sulle domande di prima, se si torna indietro)
            Some((t, until)) if (until.saturating_sub(1)..=*until).contains(&i) => t.as_str(),
            _ if q.easier == Some(i) => "Questa è più semplice, sullo stesso punto.",
            _ => "",
        }));
        let answered_count = q.given.iter().filter(|g| !g.is_none()).count();
        st.set_answered_count(answered_count as i32);
        if exam {
            let cells: Vec<NavCellVM> = (0..q.questions.len())
                .map(|k| NavCellVM {
                    n: k as i32 + 1,
                    answered: !q.given[k].is_none(),
                    unsure: q.unsure[k],
                    current: k == i,
                })
                .collect();
            let rows: Vec<NavRowVM> = cells.chunks(8).map(|c| NavRowVM { cells: model(c.to_vec()) }).collect();
            st.set_nav_rows(model(rows));
        }
        self.update_elapsed();
        self.update_next_wait();
        self.autosave_quiz();
        self.last_save = Instant::now();
    }

    pub(super) fn select_option(&mut self, k: i32) {
        let Some(q) = &mut self.quiz else { return };
        let i = q.idx;
        if q.checked[i] && !q.is_exam() {
            return;
        }
        // posizione mostrata → indice originale (lo storico usa sempre l'ordine originale)
        let k = q.perm.get(i).and_then(|p| p.get(k as usize)).copied().unwrap_or(k as usize);
        q.given[i] = if q.given[i] == Given::Option(k) && q.is_exam() { Given::None } else { Given::Option(k) };
        self.render_question();
    }

    pub(super) fn fill_edited(&mut self, text: String) {
        let Some(q) = &mut self.quiz else { return };
        let i = q.idx;
        if q.checked[i] && !q.is_exam() {
            return;
        }
        // dopo l'avviso di refuso si conferma solo riscrivendo la risposta
        let same = q.typo_warn[i]
            .as_ref()
            .is_some_and(|(w, _)| prep_core::answer::normalize(w) == prep_core::answer::normalize(&text));
        q.given[i] = Given::Text(text);
        let can = !q.given[i].is_none() && !same;
        let count = q.given.iter().filter(|g| !g.is_none()).count() as i32;
        let exam = q.is_exam();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_q_can_confirm(can);
        st.set_answered_count(count);
        drop(st);
        self.autosave_quiz();
        if exam {
            // aggiorna solo la griglia
            self.render_question();
        }
    }

    /// Solo per le prove (PREP_DEMO): la risposta giusta alla domanda corrente.
    pub(super) fn fill_right(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        let x = &q.questions[q.idx];
        q.given[q.idx] = match (x.answer, x.answers.first(), &x.numeric) {
            (Some(k), ..) => Given::Option(k),
            (_, Some(t), _) => Given::Text(t.clone()),
            (.., Some(n)) => Given::Text(n.value.to_string()),
            _ => return,
        };
        self.render_question();
    }

    pub(super) fn toggle_unsure(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        let i = q.idx;
        q.unsure[i] = !q.unsure[i];
        self.render_question();
    }

    pub(super) fn confirm(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        let i = q.idx;
        if q.given[i].is_none() || q.checked[i] {
            return;
        }
        let text = match &q.given[i] {
            Given::Text(t) => Some(t.clone()),
            _ => None,
        };
        if let Some(t) = text {
            let norm = prep_core::answer::normalize;
            if let Some((w, _)) = &q.typo_warn[i] {
                // con l'avviso si conferma solo riscrivendo; riscritta: giusta (con il segno di
                // refuso) o sbagliata come sempre
                if norm(w) == norm(&t) {
                    return;
                }
                q.typo_warn[i] = None;
                q.typo[i] = is_correct(&q.questions[i], &q.given[i]);
            } else if !q.is_sim() && !q.is_exam() {
                // refuso di una lettera, solo in allenamento e ripasso: prima si riscrive
                if let Some(right) = prep_core::answer::typo_of(&q.questions[i], &t, |s| self.content.is_fill_answer(s))
                {
                    q.typo_warn[i] = Some((t, right));
                    self.render_question();
                    return;
                }
            }
        }
        self.check(false);
    }

    /// «Non lo so»: come una conferma senza risposta. Mostra subito risposta giusta e
    /// spiegazione; nel registro è un errore (torna in ripasso) ma contato a parte, e non è
    /// mai una risposta «di fretta».
    pub(super) fn dont_know(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        let i = q.idx;
        if q.is_exam() || q.checked[i] {
            return;
        }
        q.given[i] = Given::None;
        q.dontknow[i] = true;
        q.typo_warn[i] = None;
        self.check(true);
    }

    /// Chip «Perché hai sbagliato?»: `k` in `WHY`; di nuovo sulla stessa la toglie.
    pub(super) fn set_why(&mut self, k: i32) {
        let Some(q) = &mut self.quiz else { return };
        let i = q.idx;
        // solo dopo una risposta sbagliata (le chip si vedono solo lì)
        let wrong = q.checked[i] && !q.dontknow[i] && !is_correct(&q.questions[i], &q.given[i]);
        if !wrong || q.is_sim() {
            return;
        }
        let Some((id, _)) = prep_core::session::WHY.get(k.max(0) as usize) else { return };
        q.why[i] = if q.why[i].as_deref() == Some(*id) { None } else { Some(id.to_string()) };
        self.render_question();
    }

    pub(super) fn term_toggle(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        let i = q.idx;
        if !q.checked[i] || q.is_sim() || i >= q.term.len() {
            return;
        }
        // sbagliata o «Non lo so»: ci entra già da sola
        if !is_correct(&q.questions[i], &q.given[i]) {
            return;
        }
        q.term[i] = !q.term[i];
        self.render_question();
    }

    fn check(&mut self, dontknow: bool) {
        let Some(q) = &mut self.quiz else { return };
        let i = q.idx;
        // già confermata (doppio tocco, Invio): niente tempo né ritmo contati due volte
        if q.is_exam() || q.checked[i] {
            return;
        }
        q.account_time();
        q.checked[i] = true;
        self.touch.0 = Self::now_secs();
        // ritmo: fretta, banner e attesa prima di «Avanti» dopo un errore (in simulazione no,
        // anche con la correzione a ogni domanda)
        let question = &q.questions[i];
        let wrong = dontknow || !is_correct(question, &q.given[i]);
        let rushed = !dontknow && prep_core::pace::rushed(question, q.secs[i]);
        // nella ripetizione le risposte sono appena viste: la fretta non vuol dire niente
        if !q.is_sim() && q.kind != SessionKind::Drill {
            if let Some(n) = q.pace.push(wrong, rushed) {
                q.banner = Some((prep_core::pace::banner(n), i + 1));
            }
        }
        // tre errori di fila: la prossima è più semplice, sullo stesso punto
        let stuck = (0..=i).rev().take(select::STUCK);
        let stuck = i + 1 >= select::STUCK
            && stuck.into_iter().all(|k| q.checked[k] && (q.dontknow[k] || !is_correct(&q.questions[k], &q.given[k])));
        if stuck && matches!(q.kind, SessionKind::Practice | SessionKind::Review) && q.far <= i {
            // prima tra quelle che restano nel quiz, poi tra le altre del pacchetto
            let (topic, hard) = (q.questions[i].topic.clone(), q.questions[i].difficulty);
            let ahead = (i + 1..q.questions.len())
                .filter(|&k| q.questions[k].topic == topic && q.questions[k].difficulty < hard && q.given[k].is_none())
                .min_by_key(|&k| q.questions[k].difficulty);
            let used: Vec<String> = q.questions.iter().map(|x| x.id.clone()).collect();
            let other = || select::easier(&self.content, &self.history, &q.questions[i], &used);
            let found = match ahead {
                Some(k) => {
                    q.questions.swap(i + 1, k);
                    q.perm.swap(i + 1, k);
                    true
                }
                None if i + 1 < q.questions.len() => match other().and_then(|id| self.content.question(&id)) {
                    Some(x) => {
                        q.perm[i + 1] = prep_core::model::display_order(&x.options);
                        q.questions[i + 1] = x.clone();
                        true
                    }
                    None => false,
                },
                None => false,
            };
            if found {
                // l'avviso sulla fretta, se c'è, conta di più
                if q.banner.as_ref().is_none_or(|(_, until)| *until < i + 1) {
                    q.easier = Some(i + 1);
                }
            }
        }
        let question = &q.questions[i];
        // nelle prove automatiche (PREP_DEMO) «Avanti» resta subito attivo, salvo PREP_DEMO_PAUSE
        let demo = std::env::var_os("PREP_DEMO").is_some() && std::env::var_os("PREP_DEMO_PAUSE").is_none();
        // in simulazione no: l'attesa mangerebbe il tempo della prova
        if wrong && !q.is_sim() && self.store.settings().pause_after_wrong && !demo {
            let wait = prep_core::pace::wait_after_wrong(question.explanation.chars().count());
            q.next_len = wait;
            q.next_at = Some(Instant::now() + Duration::from_secs_f64(wait));
        }
        self.render_question();
    }

    pub(super) fn goto(&mut self, k: usize) {
        if self.quiz.as_ref().is_none_or(|q| k >= q.questions.len()) {
            return;
        }
        self.contest_flush();
        let Some(q) = &mut self.quiz else { return };
        q.leave();
        q.idx = k;
        q.far = q.far.max(k);
        self.render_question();
    }

    pub(super) fn next(&mut self) {
        let Some(q) = &self.quiz else { return };
        // durante l'attesa dopo un errore «Avanti» funziona (e segna la spiegazione saltata); non
        // subito dopo la conferma, dove il secondo di due tocchi finirebbe su «Avanti»
        if q.next_at.is_some() && q.shown_at.elapsed() < DOUBLE_TAP {
            return;
        }
        let (i, n, exam) = (q.idx, q.questions.len(), q.is_exam());
        if i + 1 < n && !self.evening_over(&q.title) {
            self.goto(i + 1);
        } else if !exam {
            self.finish_quiz();
        }
    }

    /// Salta la domanda: passa alla successiva lasciandola senza risposta (non viene
    /// registrata e non torna in coda). Sull'ultima domanda chiude l'allenamento, quindi si può
    /// concludere senza rispondere a tutto.
    pub(super) fn skip(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        if q.is_exam() {
            return;
        }
        if !q.checked[q.idx] {
            q.account_time();
            q.given[q.idx] = Given::None;
        }
        self.next();
    }

    pub(super) fn prev(&mut self) {
        let Some(q) = &self.quiz else { return };
        if q.idx > 0 {
            let k = q.idx - 1;
            self.goto(k);
        }
    }

    pub(super) fn request_finish(&mut self) {
        let Some(q) = &self.quiz else { return };
        let omitted = q.given.iter().filter(|g| g.is_none()).count();
        let unsure = q.unsure.iter().filter(|u| **u).count();
        let text = format!(
            "{} risposte date, {} senza risposta (valgono 0), {} segnate insicure.",
            q.questions.len() - omitted,
            omitted,
            unsure
        );
        // «prova» e «Consegna» solo per la simulazione; il quiz di pratica si finisce
        let (title, ok) =
            if q.is_sim() { ("Consegnare la prova?", "Consegna") } else { ("Finire il quiz?", "Finisci") };
        self.open_dialog(Dialog::SubmitExam, title, &text, ok);
    }

    pub(super) fn finish_quiz(&mut self) {
        self.tick.stop();
        self.contest_flush();
        // il tempo del quiz entra subito nel registro (serie e punti dei risultati)
        let auto = self.study_auto;
        self.auto_end(Self::now_secs());
        let Some(mut q) = self.quiz.take() else {
            self.clear_saved_quiz();
            return;
        };
        q.leave();
        self.result_perm = q.questions.iter().map(|x| x.id.clone()).zip(q.perm.iter().cloned()).collect();
        let rules = self.content.syllabus().exam.clone();
        // simulazione (anche con la correzione a ogni domanda): si registrano tutte le domande
        let sim = q.is_sim();
        // risposte date di fretta (tempo fino alla conferma, non con la lettura della spiegazione)
        let given: Vec<(f64, bool, f64)> = (0..q.questions.len())
            .filter(|&k| q.kind != SessionKind::Drill && (sim || q.checked[k]) && !q.dontknow[k])
            .map(|k| {
                let x = &q.questions[k];
                (q.secs[k], is_correct(x, &q.given[k]), prep_core::pace::threshold(x))
            })
            .collect();
        self.quiz_pts = self.quiz_points(auto, &q, &given);
        let answers = if sim { vec![] } else { given };
        let skipped = (0..q.questions.len()).filter(|&k| q.skipped_read(k)).count();
        self.rush_line = prep_core::pace::summary(&answers);
        self.skip_line = prep_core::pace::skipped_line(skipped);
        let mut items = Vec::new();
        for (k, question) in q.questions.iter().enumerate() {
            if !sim && !q.checked[k] {
                continue;
            }
            let given = q.given[k].to_record();
            items.push(Item {
                id: question.id.clone(),
                topic: question.topic.clone(),
                kind: "q".into(),
                correct: Some(given.is_some() && is_correct(question, &q.given[k])),
                contested: matches!(&q.given[k], Given::Text(t) if is_correct(question, &q.given[k])
                    && self.accepted.accepts(&question.id, t.trim())),
                given,
                unsure: q.unsure[k] && q.kind != SessionKind::Drill,
                grade: None,
                flag: None,
                secs: q.secs[k].round() as u32,
                read_secs: q.read_secs[k].round() as u32,
                why: q.why[k].clone(),
                note: None,
                dontknow: q.dontknow[k],
                typo: q.typo[k] && is_correct(question, &q.given[k]),
                term: q.term.get(k).copied().unwrap_or(false),
                skip_read: q.skipped_read(k),
            });
        }
        if items.is_empty() {
            self.clear_saved_quiz();
            self.evening_drop();
            let back = if q.unit.is_some() && self.session_return.is_none() { P_UNIT } else { self.session_end_page() };
            self.set_page(back);
            return;
        }
        let now = Utc::now();
        let mut session = Session {
            schema: 1,
            id: Session::new_id(q.kind, q.subject.as_deref(), q.started),
            kind: q.kind,
            subject: q.subject.clone(),
            unit: q.unit.clone(),
            started_at: q.started,
            ended_at: now,
            app_version: APP_VERSION.into(),
            device: device_name(),
            items,
            score: None,
            weights: q.weights.clone(),
            scores: Default::default(),
            minutes: q.minutes,
        };
        // simulazione con più materie: la soglia vale per ciascuna, non per il totale
        session.rescore(&self.content, &rules, false);
        let sname = q.subject.as_deref().and_then(|s| self.content.subject(s)).map(|s| s.name.clone());
        let msg = session.commit_message(sname.as_deref());
        match self.store.record_session(&session, &msg) {
            Ok(()) => self.clear_saved_quiz(),
            Err(e) => self.toast(format!("Errore salvataggio: {e}")),
        }
        let topics: std::collections::BTreeSet<String> = session.items.iter().map(|i| i.topic.clone()).collect();
        let stars = |c: &Ctrl| -> Vec<u8> {
            topics.iter().map(|t| prep_core::stages::stage(&c.content, &c.history, t).stars).collect()
        };
        let before = stars(self);
        self.reload_progress();
        let after = stars(self);
        self.refresh_all();
        if self.evening.is_some() && q.title == nudge::EVENING {
            self.start_sync(false);
            return self.evening_end(session.items.len());
        }
        self.results_from_log = false;
        self.show_results(&session, &q.title);
        // la stella più alta presa con questo quiz
        let new = topics.iter().zip(before.iter().zip(&after)).filter(|(_, (b, a))| a > b);
        if let Some((t, (_, n))) = new.max_by_key(|(_, (_, a))| **a) {
            self.show_star(t, *n);
        }
        self.start_sync(false);
    }

    /// «Terza stella», e la coppa se con quella l'unità è tutta a tre stelle.
    fn show_star(&mut self, topic: &str, n: u8) {
        if !self.nudge().on(prep_core::nudge::Voice::Streak) && self.nudge().level == prep_core::nudge::Level::Calm {
            return;
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_r_star(n as i32);
        st.set_r_star_name(ss(self.content.topic(topic).map_or("", |t| t.name.as_str())));
        let unit = self.content.unit_of_topic(topic).filter(|_| n == 3);
        let cup = unit.filter(|u| {
            let of = |t: &str| prep_core::stages::stage(&self.content, &self.history, t);
            prep_core::stages::cup(&u.topics.iter().map(|t| of(&t.id)).collect::<Vec<_>>()).is_some()
        });
        st.set_r_cup(ss(cup.map_or("", |u| u.name.as_str())));
        // la prima e la seconda sono una riga nei risultati, la terza si prende lo schermo
        st.set_r_star_step(if n == 3 { 1 } else { 0 });
    }

    pub(super) fn show_results(&mut self, s: &Session, title: &str) {
        self.results_title = title.to_string();
        self.results_score(s, title);
        self.show_quiz_points();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_r_rating(0);
        st.set_r_feedback(ss(""));
        st.set_r_feedback_sent(false);
        st.set_r_star(0);
        st.set_r_star_step(0);
        self.results = Some(s.clone());
        self.render_results();
        self.set_page(P_RESULTS);
    }

    /// Risultati ricalcolati (es. dopo una contestazione): il feedback scritto resta.
    pub(super) fn refresh_results(&mut self, s: Session) {
        let title = self.results_title.clone();
        self.results_score(&s, &title);
        self.results = Some(s);
        self.render_results();
    }

    /// Punti del quiz appena finito: quelli del tempo, presi dal registro del cronometro (che è
    /// partito da solo: `auto`; in una sessione vera sono già nel suo conto), più quelli per le
    /// giuste di fila, che entrano qui nel registro.
    fn quiz_points(&mut self, auto: bool, q: &Quiz, answers: &[(f64, bool, f64)]) -> Option<(String, String, bool)> {
        use prep_core::group::State;
        let now = Self::now_secs();
        let (mut secs, mut pts) = (0, 0.0);
        if auto {
            // il quiz può essere stato ripreso: i suoi tratti sono quelli con lo stesso nome
            let what = self.study_log.past.last()?.segs.last()?.what.clone();
            let from = q.started.timestamp();
            for g in self.study_log.past.iter().flat_map(|l| &l.segs).filter(|g| g.start >= from && g.what == what) {
                secs += g.end - g.start;
                pts += (g.end - g.start) as f64 * g.mult;
            }
        } else if self.study_state == State::Studying {
            secs = q.secs.iter().chain(&q.read_secs).sum::<f64>() as i64;
            pts = secs as f64 * self.score_now(now).mult;
        }
        if secs <= 0 {
            return None;
        }
        let run = prep_core::pace::run_bonus(answers, pts);
        if run > 0.0 {
            self.study_log.add_extra(now, run, &Local);
            let _ = self.study_log.save(&self.store.base);
            self.group_send();
            self.card_stored.0 = 0;
            self.group_store_card(now);
        }
        let extra = if run > 0.0 { format!(" + {} per le giuste di fila", group::fmt_pts(run)) } else { String::new() };
        if !auto {
            let sub = if run > 0.0 {
                format!("Nel conto della sessione{extra}")
            } else {
                "Già nel conto della sessione".into()
            };
            return Some((format!("{} in pista", hm(secs as u64)), sub, false));
        }
        let mult = it1(pts / secs as f64);
        pts += run;
        let laps = (pts / prep_core::score::LAP_PTS) as u64;
        let mut top = format!("{} punti", group::fmt_pts(pts));
        match laps {
            0 => {}
            1 => top.push_str(" · 1 giro"),
            n => top.push_str(&format!(" · {n} giri")),
        }
        Some((top, format!("{} × {mult}{extra}", hm(secs as u64)), true))
    }

    /// Striscia dei punti nei risultati, con il proprio mezzo che la attraversa; di notte
    /// (23:00–7:30) solo i punti.
    fn show_quiz_points(&mut self) {
        let pts = self.quiz_pts.clone().filter(|_| !self.results_from_log);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let now = Local::now().time();
        use chrono::Timelike;
        let night = now.hour() >= 23 || now.hour() < 7 || (now.hour() == 7 && now.minute() < 30);
        let mut frames = Vec::new();
        if pts.as_ref().is_some_and(|p| p.2) && !night {
            let set = self.store.settings();
            let c = self.my_color() & 0xff_ffff;
            frames = group::side_frames(&set.car_skin, c, &set.car_abiti);
        }
        st.set_r_run_frames(model(frames));
        let (a, b, _) = pts.unwrap_or_default();
        st.set_r_pts_sub(ss(b));
        st.set_r_pts(ss(a));
    }

    fn results_score(&mut self, s: &Session, title: &str) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let sc = s.score.clone().unwrap_or_default();
        let exam = s.kind == SessionKind::Exam;
        st.set_r_title(ss(match s.kind {
            SessionKind::Drill => format!("Ripetizione · {title}"),
            _ => title.to_string(),
        }));
        // «Rifai queste N»: appena finiti (una simulazione rifatta non cambia il suo voto)
        let again = s.items.iter().filter(|i| i.kind == "q" && i.correct != Some(true)).count();
        let drillable =
            matches!(s.kind, SessionKind::Practice | SessionKind::Review | SessionKind::Drill | SessionKind::Exam);
        st.set_r_drill_n(if drillable && !self.results_from_log { again as i32 } else { 0 });
        st.set_r_is_exam(exam);
        self.show_more(s);
        let timed: Vec<u32> = s.items.iter().map(|i| i.secs).filter(|x| *x > 0).collect();
        let avg = if timed.is_empty() { 0.0 } else { timed.iter().sum::<u32>() as f64 / timed.len() as f64 };
        // più materie: ognuna con i suoi punti e la sua soglia (anche nelle prove salvate prima,
        // che avevano solo il totale)
        let rules = self.content.syllabus().exam.clone();
        let subjects = self.subject_rows(s, false);
        let passed = s.exam_passed(&self.content, &rules);
        st.set_r_passed(passed.unwrap_or(false));
        let why = prep_core::session::why_counts(&s.items);
        st.set_r_why(ss(if exam || why.iter().all(|n| *n == 0) {
            String::new()
        } else {
            // nell'ordine di `prep_core::session::WHY`
            let names = [
                ("distrazione", "distrazioni"),
                ("che non sapevi", "che non sapevi"),
                ("errore di calcolo", "errori di calcolo"),
                ("tranello", "tranelli"),
            ];
            let parts: Vec<String> = names
                .iter()
                .zip(why)
                .filter(|(_, n)| *n > 0)
                .map(|((one, many), n)| format!("{n} {}", if n == 1 { one } else { many }))
                .collect();
            format!("Perché: {}", parts.join(" · "))
        }));
        let fresh = !self.results_from_log;
        let line = |l: &Option<String>| ss(l.as_deref().filter(|_| fresh && !exam).unwrap_or(""));
        st.set_r_rush(line(&self.rush_line));
        st.set_r_skip_read(line(&self.skip_line));
        // completamenti a parole sbagliati, «Non lo so» o fissati: sono nei termini
        let terms = s
            .items
            .iter()
            .filter(|i| i.kind == "q" && (i.correct != Some(true) || i.term))
            .filter(|i| prep_core::contest::contestable(&self.content, &i.id))
            .count();
        st.set_r_terms(ss(match terms {
            n if n == 0 || !fresh || exam || s.kind == SessionKind::Drill => String::new(),
            1 => "1 parola nei termini da fissare".into(),
            n => format!("{n} parole nei termini da fissare"),
        }));
        // Traguardo: anello, quattro riquadri, piano e serie
        let total = sc.correct + sc.wrong + sc.omitted;
        st.set_r_right(sc.correct as i32);
        st.set_r_wrong(sc.wrong as i32);
        st.set_r_skipped(sc.omitted as i32);
        st.set_r_avg(ss(if timed.is_empty() { "—".to_string() } else { mmss(avg) }));
        let multi = subjects.len() > 1;
        if multi {
            let ok = subjects.iter().filter(|r| r.passed).count();
            st.set_r_big(ss(ok.to_string()));
            let what = if ok == 1 { "materia superata" } else { "materie superate" };
            st.set_r_big_sub(ss(format!("{what} su {}", subjects.len())));
            st.set_r_of(ss(format!("su {}", subjects.len())));
            st.set_r_frac(ok as f32 / subjects.len() as f32);
        } else if exam && sc.max > 0.0 {
            st.set_r_big(ss(it1(sc.points)));
            let max = it1(sc.max);
            let max = max.trim_end_matches(",0");
            st.set_r_big_sub(ss(format!("punti su {max}")));
            st.set_r_of(ss(format!("punti\nsu {max}")));
            st.set_r_frac((sc.points / sc.max).clamp(0.0, 1.0) as f32);
        } else {
            st.set_r_big(ss(sc.correct.to_string()));
            st.set_r_big_sub(ss(format!("giuste su {total}")));
            st.set_r_of(ss(format!("su {total}")));
            st.set_r_frac(if total > 0 { sc.correct as f32 / total as f32 } else { 0.0 });
        }
        st.set_r_subjects(model(if multi { subjects } else { Vec::new() }));
    }

    /// "C) testo" con la lettera mostrata nel quiz (le opzioni erano mescolate) per una
    /// risposta registrata con la lettera originale.
    pub(super) fn shown_answer(&self, q: Option<&Question>, given: Option<&str>) -> String {
        let Some(g) = given else { return String::new() };
        let Some(q) = q.filter(|q| q.kind == QKind::Mcq) else {
            return g.to_string();
        };
        let Some(orig) = g.chars().next().filter(|c| ('A'..='E').contains(c)).map(|c| (c as u8 - b'A') as usize) else {
            return g.to_string();
        };
        let shown = self.result_perm.get(&q.id).and_then(|p| p.iter().position(|&k| k == orig)).unwrap_or(orig);
        match q.options.get(orig) {
            Some(t) => format!("{}) {}", prep_core::model::letter(shown), t),
            None => g.to_string(),
        }
    }

    pub(super) fn render_results(&mut self) {
        let Some(s) = &self.results else { return };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let pace = exam_pace(self.content.syllabus().exam.minutes, self.content.syllabus().exam.questions);
        let items: Vec<ResultItemVM> = s
            .items
            .iter()
            .enumerate()
            .map(|(k, it)| {
                let q = self.content.question(&it.id);
                // la risposta data senza la lettera: qui le opzioni non ci sono
                let plain = |g: Option<&str>| {
                    let full = self.shown_answer(q, g);
                    match q {
                        Some(q) if q.kind == QKind::Mcq => {
                            full.split_once(") ").map(|x| x.1.to_string()).unwrap_or(full)
                        }
                        _ => full,
                    }
                };
                ResultItemVM {
                    n: k as i32 + 1,
                    text: tx(&q.map(|q| q.text.clone()).unwrap_or(it.id.clone())),
                    // «Non lo so» ha il trattino, come le saltate: non è una risposta sbagliata
                    status: match (&it.given, it.correct) {
                        _ if it.dontknow => 2,
                        (None, _) => 2,
                        (_, Some(true)) => 0,
                        _ => 1,
                    },
                    unsure: self.history.flagged.contains(&it.id),
                    can_contest: it.correct != Some(true)
                        && !it.given.as_deref().is_some_and(|g| self.rejected.accepts(&it.id, g))
                        && it
                            .given
                            .as_deref()
                            .is_some_and(|g| prep_core::contest::can_contest(&self.content, &it.id, g.trim())),
                    contested: it.contested,
                    given: tx(&if it.dontknow {
                        "non lo so".to_string()
                    } else {
                        self.shown_answer(q, it.given.as_deref())
                    }),
                    correct_text: tx(&q
                        .map(|q| match q.answer {
                            Some(a) if q.kind == QKind::Mcq => {
                                self.shown_answer(Some(q), Some(&prep_core::model::letter(a).to_string()))
                            }
                            _ => q.correct_text(),
                        })
                        .unwrap_or_default()),
                    given_short: tx(&plain(it.given.as_deref())),
                    correct_short: tx(&q
                        .map(|q| match q.answer {
                            Some(a) if q.kind == QKind::Mcq => q.options.get(a).cloned().unwrap_or_default(),
                            _ => q.correct_text(),
                        })
                        .unwrap_or_default()),
                    explanation: tx(&q
                        .map(|q| match self.result_perm.get(&q.id) {
                            Some(p) => prep_core::model::remap_explanation(&q.explanation, p, &q.options),
                            None => q.explanation.clone(),
                        })
                        .unwrap_or_default()),
                    ref_label: ss(q
                        .and_then(|q| self.content.resolve_ref(q.book_ref.as_ref(), &q.topic))
                        .map(|r| self.content.ref_label(&r))
                        .unwrap_or_default()),
                    secs: ss(if it.secs > 0 { mmss(it.secs as f64) } else { String::new() }),
                    slow: it.secs as f64 > pace,
                }
            })
            .collect();
        let marks: Vec<i32> = items.iter().map(|i| i.status).collect();
        if let Some(m) = sync_model(st.get_r_marks(), marks) {
            st.set_r_marks(m);
        }
        // prima quelle da rivedere, poi le giuste
        let (good, bad): (Vec<_>, Vec<_>) = items.into_iter().partition(|i| i.status == 0);
        // stesso numero di righe (bandierina): sul posto, così la domanda aperta resta aperta
        let put = |cur: ModelRc<ResultItemVM>, v: Vec<ResultItemVM>| {
            if cur.row_count() == v.len() {
                sync_model(cur, v)
            } else {
                Some(model(v))
            }
        };
        if let Some(m) = put(st.get_r_items(), bad) {
            st.set_r_items(m);
        }
        if let Some(m) = put(st.get_r_good(), good) {
            st.set_r_good(m);
        }
        st.set_r_sync(ss(sync::status_line(&self.store)));
    }

    pub(super) fn result_toggle_flag(&mut self, k: usize) {
        let Some(id) = self.results.as_ref().and_then(|s| s.items.get(k)).map(|i| i.id.clone()) else {
            return;
        };
        self.toggle_flag(&id, false);
        self.render_results();
    }

    /// Dai risultati a un altro quiz.
    pub(super) fn results_leave(&mut self) {
        {
            let ui = self.ui();
            let st = ui.global::<AppState>();
            if !st.get_r_feedback_sent() && (st.get_r_rating() > 0 || !st.get_r_feedback().trim().is_empty()) {
                self.send_session_feedback();
            }
        }
        self.flush_flags();
        self.results = None;
    }

    /// «Rifai le N sbagliate ora»: le sole domande sbagliate (o «Non lo so») dei risultati aperti,
    /// subito, con le opzioni rimescolate. È una ripetizione: conta solo come tempo di studio.
    pub(super) fn results_drill(&mut self) {
        let Some(s) = self.results.clone() else { return };
        let ids: Vec<String> =
            s.items.iter().filter(|i| i.kind == "q" && i.correct != Some(true)).map(|i| i.id.clone()).collect();
        if ids.is_empty() {
            return;
        }
        self.results_leave();
        let title = self.results_title.clone();
        self.start_quiz(SessionKind::Drill, ids, title, s.subject.clone(), s.unit.clone());
    }

    pub(super) fn results_close(&mut self) {
        {
            let ui = self.ui();
            let st = ui.global::<AppState>();
            if !st.get_r_feedback_sent() && (st.get_r_rating() > 0 || !st.get_r_feedback().trim().is_empty()) {
                self.send_session_feedback();
            }
        }
        let unit = self.results.as_ref().and_then(|s| s.unit.clone());
        self.results = None;
        self.flush_flags();
        if std::mem::take(&mut self.results_from_log) {
            self.refresh_simlog();
            self.set_page(P_SIMLOG);
        } else if self.session_return.is_some() {
            // si torna dove il quiz era partito (piano di oggi, obiettivi, unità, libro…)
            if let Some(u) = unit {
                self.unit_id = u;
            }
            let back = self.session_end_page();
            self.set_page(back);
        } else if let Some(u) = unit {
            self.unit_id = u;
            self.refresh_unit();
            self.set_page(P_UNIT);
        } else {
            self.set_page(self.tab_return());
        }
    }

    // ---------- segnalazioni ----------

    pub(super) fn toggle_flag(&mut self, id: &str, debounce: bool) {
        let now_on = !self.history.flagged.contains(id);
        self.pending_flags.insert(id.to_string(), now_on);
        if now_on {
            self.history.flagged.insert(id.to_string());
        } else {
            self.history.flagged.remove(id);
        }
        self.progress = compute(&self.content, &self.history, self.assessment.as_ref());
        self.refresh_flags();
        self.refresh_home();
        if debounce {
            self.flag_timer.start(TimerMode::SingleShot, Duration::from_secs(6), || {
                with_ctrl(|c| c.flush_flags());
            });
        }
    }

    pub(super) fn flush_flags(&mut self) {
        self.flag_timer.stop();
        if self.pending_flags.is_empty() {
            return;
        }
        let pending = std::mem::take(&mut self.pending_flags);
        // ricostruisci lo stato "vero" dalle sessioni e registra solo i cambi effettivi
        let base = build_history(&self.sessions);
        let items: Vec<Item> = pending
            .into_iter()
            .filter(|(id, on)| base.flagged.contains(id) != *on)
            .map(|(id, on)| {
                let topic = self
                    .content
                    .question(&id)
                    .map(|q| q.topic.clone())
                    .or_else(|| self.content.card(&id).map(|c| c.topic.clone()))
                    .unwrap_or_default();
                Item {
                    id,
                    topic,
                    kind: "flag".into(),
                    given: None,
                    correct: None,
                    unsure: on,
                    grade: None,
                    flag: Some(on),
                    secs: 0,
                    note: None,
                    dontknow: false,
                    read_secs: 0,
                    why: None,
                    contested: false,
                    typo: false,
                    term: false,
                    skip_read: false,
                }
            })
            .collect();
        if items.is_empty() {
            return;
        }
        let now = Utc::now();
        let s = Session {
            schema: 1,
            id: Session::new_id(SessionKind::Flags, None, now),
            kind: SessionKind::Flags,
            subject: None,
            unit: None,
            started_at: now,
            ended_at: now,
            app_version: APP_VERSION.into(),
            device: device_name(),
            items,
            score: None,
            weights: Default::default(),
            scores: Default::default(),
            minutes: None,
        };
        let msg = s.commit_message(None);
        if let Err(e) = self.store.record_session(&s, &msg) {
            self.toast(format!("Errore salvataggio: {e}"));
        }
        self.reload_progress();
        self.refresh_all();
        self.start_sync(false);
    }
}
