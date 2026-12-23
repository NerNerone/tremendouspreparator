//! Flashcard: mazzi, ripasso dilazionato, valutazione.

use super::*;

impl Ctrl {
    // ---------- flashcard ----------

    pub(super) fn start_cards(&mut self, kind: &str, id: &str) {
        if kind == "terms" || kind == "terms-short" {
            return self.start_terms(kind == "terms-short");
        }
        // «learned-…»: le carte già studiate e non in scadenza (ripasso libero)
        let (learned, kind) = match kind.strip_prefix("learned-") {
            Some(k) => (true, k),
            None => (false, kind),
        };
        let scope = Self::scope_of(kind, id);
        let ids = if kind == "flagged" {
            let mut v = self.flagged_cards();
            v.truncate(CARDS_MAX);
            v
        } else if learned {
            select::learned_cards(&self.content, &self.history, &scope, Utc::now(), CARDS_MAX)
        } else {
            select::flashcards(&self.content, &self.history, &scope, Utc::now(), CARDS_MAX, CARDS_NEW)
        };
        if ids.is_empty() {
            self.toast(if learned {
                "Nessuna flashcard già studiata qui"
            } else {
                "Nessuna flashcard da ripassare ora"
            });
            return;
        }
        let subject = match &scope {
            Scope::Subject(s) => Some(s.clone()),
            Scope::Unit(u) => self
                .content
                .unit(u)
                .and_then(|u| u.topics.first())
                .and_then(|t| self.content.subject_of_topic(&t.id))
                .map(|s| s.id.clone()),
            _ => None,
        };
        self.run_cards(ids, subject);
    }

    /// Fa partire proprio queste carte.
    pub(super) fn run_cards(&mut self, ids: Vec<String>, subject: Option<String>) {
        self.cards = Some(CardRun {
            subject,
            terms: false,
            deadline: None,
            queue: ids,
            requeued: BTreeMap::new(),
            idx: 0,
            flipped: false,
            unsure: false,
            items: vec![],
            started: Utc::now(),
            shown_at: Instant::now(),
            saved: false,
        });
        self.render_card();
        self.set_page(P_CARDS);
    }

    /// Il mazzo «Termini da fissare» adesso.
    pub(super) fn terms_deck(&self) -> Vec<prep_core::terms::Term> {
        prep_core::terms::deck(&self.content, &self.history, Utc::now())
    }

    /// Ripasso dei termini da fissare: tutti, o 5 minuti (si chiude alla prima carta dopo).
    fn start_terms(&mut self, short: bool) {
        let ids: Vec<String> = self.terms_deck().into_iter().map(|t| t.id).collect();
        if ids.is_empty() {
            self.toast("Nessun termine da fissare");
            return;
        }
        self.cards = Some(CardRun {
            subject: None,
            terms: true,
            deadline: short.then(|| Instant::now() + std::time::Duration::from_secs(prep_core::terms::SHORT_SECS)),
            queue: ids,
            requeued: BTreeMap::new(),
            idx: 0,
            flipped: false,
            unsure: false,
            items: vec![],
            started: Utc::now(),
            shown_at: Instant::now(),
            saved: false,
        });
        self.render_card();
        self.set_page(P_CARDS);
    }

    /// Una carta del mazzo termini: la domanda davanti, risposta e prima frase della spiegazione dietro.
    fn render_term(&self, id: &str) {
        let Some(q) = self.content.question(id) else { return };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let now = Utc::now();
        let deck = self.terms_deck();
        let t = deck.iter().find(|t| t.id == id);
        st.set_c_kicker(ss(t.map(|t| prep_core::terms::kicker(t, now)).unwrap_or_else(|| "COMPLETAMENTO".into())));
        let known = t.map_or(0, |t| t.known);
        let need = prep_core::terms::KNOWN_TO_LEAVE;
        st.set_c_help(ss(if known + 1 >= need {
            format!("ancora un «Lo so» ({known} di {need})")
        } else {
            format!("{need} «Lo so» per toglierla")
        }));
        st.set_c_front(tx(&q.text));
        st.set_c_back(tx(q.answers.first().map(String::as_str).unwrap_or("")));
        st.set_c_back_note(tx(&prep_core::terms::first_sentence(&q.explanation)));
        let fig = self.figure_image(&q.figure);
        st.set_c_has_figure(fig.is_some());
        st.set_c_figure(fig.unwrap_or_default());
        st.set_c_has_back_figure(false);
        st.set_c_back_figure(Default::default());
        st.set_c_figure_alt(tx(&q.figure_alt));
        st.set_c_topic(ss(self.content.topic(&q.topic).map(|t| t.name.clone()).unwrap_or_default()));
        st.set_c_ref(ss(self
            .content
            .resolve_ref(q.book_ref.as_ref(), &q.topic)
            .map(|x| self.content.ref_label(&x))
            .unwrap_or_default()));
    }

    pub(super) fn render_card(&mut self) {
        let Some(r) = &self.cards else { return };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let done = r.idx >= r.queue.len();
        st.set_c_done(done);
        st.set_c_total(r.queue.len() as i32);
        st.set_c_index(r.idx.min(r.queue.len()) as i32);
        st.set_c_terms(r.terms);
        if done && r.terms {
            let good = r.items.iter().filter(|i| i.grade.unwrap_or(0) >= 2).count();
            let left = self.terms_deck().len();
            st.set_c_summary(ss(format!(
                "Ripassati {} termini\n{} saputi · {} ancora da fissare",
                r.items.len(),
                good,
                left
            )));
            return;
        }
        if done {
            let unsure = r.items.iter().filter(|i| i.unsure).count();
            let good = r.items.iter().filter(|i| i.grade.unwrap_or(0) >= 2).count();
            st.set_c_summary(ss(format!("Ripassate {} carte\n{} sapute · {} insicure", r.items.len(), good, unsure)));
            return;
        }
        if r.terms {
            let (flipped, unsure, id) = (r.flipped, r.unsure, r.queue[r.idx].clone());
            self.render_term(&id);
            st.set_c_flipped(flipped);
            st.set_c_unsure(unsure);
            return;
        }
        st.set_c_back_note(ss(""));
        let Some(card) = self.content.card(&r.queue[r.idx]) else {
            return;
        };
        st.set_c_front(tx(&card.front));
        st.set_c_back(tx(&card.back));
        let front = self.figure_image(&card.figure);
        let back = self.figure_image(&card.back_figure);
        st.set_c_has_figure(front.is_some());
        st.set_c_figure(front.unwrap_or_default());
        st.set_c_has_back_figure(back.is_some());
        st.set_c_back_figure(back.unwrap_or_default());
        st.set_c_figure_alt(tx(&card.figure_alt));
        st.set_c_topic(ss(self.content.topic(&card.topic).map(|t| t.name.clone()).unwrap_or_default()));
        st.set_c_ref(ss(self
            .content
            .resolve_ref(card.book_ref.as_ref(), &card.topic)
            .map(|x| self.content.ref_label(&x))
            .unwrap_or_default()));
        st.set_c_flipped(r.flipped);
        st.set_c_unsure(r.unsure);
    }

    pub(super) fn card_flip(&mut self) {
        if let Some(r) = &mut self.cards {
            r.flipped = !r.flipped;
            let ui = self.ui.upgrade().expect("finestra");
            let st = ui.global::<AppState>();
            st.set_c_note_shown(if r.flipped { st.get_c_note() } else { ss("") });
        }
        self.render_card();
    }

    pub(super) fn card_toggle_unsure(&mut self) {
        if let Some(r) = &mut self.cards {
            r.unsure = !r.unsure;
        }
        self.render_card();
    }

    pub(super) fn card_grade(&mut self, g: i32) {
        let Some(r) = &mut self.cards else { return };
        if r.idx >= r.queue.len() {
            return;
        }
        let id = r.queue[r.idx].clone();
        let terms = r.terms;
        let topic = if terms {
            self.content.question(&id).map(|q| q.topic.clone()).unwrap_or_default()
        } else {
            self.content.card(&id).map(|c| c.topic.clone()).unwrap_or_default()
        };
        let secs = Instant::now().duration_since(r.shown_at).as_secs() as u32;
        r.items.push(Item {
            id: id.clone(),
            topic,
            kind: if terms { "term" } else { "card" }.into(),
            given: None,
            correct: None,
            unsure: r.unsure,
            grade: Some(g.clamp(0, if terms { 2 } else { 3 }) as u8),
            flag: None,
            secs,
            contested: false,
            note: {
                let ui = self.ui.upgrade().expect("finestra");
                let st = ui.global::<AppState>();
                let n = st.get_c_note().trim().to_string();
                st.set_c_note(ss(""));
                st.set_c_note_shown(ss(""));
                (!n.is_empty()).then_some(n)
            },
            dontknow: false,
            read_secs: 0,
            why: None,
            typo: false,
            term: false,
            skip_read: false,
        });
        if g == 0 {
            let n = r.requeued.entry(id.clone()).or_insert(0);
            if *n < 2 {
                *n += 1;
                r.queue.push(id);
            }
        }
        r.idx += 1;
        r.flipped = false;
        r.unsure = false;
        r.shown_at = Instant::now();
        // 5 minuti: finito il tempo, la sessione si chiude alla carta che si sta valutando
        if r.deadline.is_some_and(|d| Instant::now() >= d) {
            r.queue.truncate(r.idx);
        }
        let done = r.idx >= r.queue.len();
        if done {
            let n = r.items.len();
            self.save_cards();
            if self.evening.is_some() {
                return self.evening_cards_done(n);
            }
        }
        self.render_card();
    }

    pub(super) fn save_cards(&mut self) {
        let Some(r) = &mut self.cards else { return };
        if r.saved || r.items.is_empty() {
            return;
        }
        r.saved = true;
        self.auto_end(Self::now_secs());
        let Some(r) = &mut self.cards else { return };
        let kind = if r.terms { SessionKind::Terms } else { SessionKind::Flashcards };
        let s = Session {
            schema: 1,
            id: Session::new_id(kind, r.subject.as_deref(), r.started),
            kind,
            subject: r.subject.clone(),
            unit: None,
            started_at: r.started,
            ended_at: Utc::now(),
            app_version: APP_VERSION.into(),
            device: device_name(),
            items: r.items.clone(),
            score: None,
            weights: Default::default(),
            scores: Default::default(),
            minutes: None,
        };
        let sname = r.subject.as_deref().and_then(|x| self.content.subject(x)).map(|x| x.name.clone());
        let msg = s.commit_message(sname.as_deref());
        if let Err(e) = self.store.record_session(&s, &msg) {
            self.toast(format!("Errore salvataggio: {e}"));
        }
        self.reload_progress();
        self.refresh_all();
        self.start_sync(false);
    }

    pub(super) fn cards_close(&mut self) {
        self.save_cards();
        self.cards = None;
        self.evening_drop();
        let back = self.session_end_page();
        self.set_page(back);
    }
}
