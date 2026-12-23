//! «La mia risposta era giusta»: contestare la correzione di un completamento.
//! Logica in `prep_core::contest`; qui il dialogo, il salvataggio e l'aggiornamento della UI.

use super::*;
use prep_core::contest;

impl Ctrl {
    /// «Era giusta» su un completamento sbagliato del quiz: conta giusta subito, senza finestre;
    /// di nuovo, si annulla. Si salva solo lasciando la domanda (vedi [`Self::contest_flush`]).
    pub(super) fn contest_quiz_toggle(&mut self) {
        let Some(q) = &mut self.quiz else { return };
        if q.is_exam() {
            return;
        }
        let i = q.idx;
        if let Some((id, given)) = q.contest.take() {
            for question in q.questions.iter_mut().filter(|x| x.id == id) {
                question.answers.retain(|a| *a != given);
            }
        } else {
            let Given::Text(given) = &q.given[i] else { return };
            let (id, given) = (q.questions[i].id.clone(), given.trim().to_string());
            if !q.checked[i] || self.rejected.accepts(&id, &given) || !contest::can_contest(&self.content, &id, &given)
            {
                return;
            }
            q.questions[i].answers.push(given.clone());
            q.contest = Some((id, given));
            // niente da rileggere e niente da spiegare
            q.next_at = None;
            q.why[i] = None;
        }
        self.render_question();
    }

    /// Si lascia la domanda: «Era giusta» si salva.
    pub(super) fn contest_flush(&mut self) {
        if let Some((id, given)) = self.quiz.as_mut().and_then(|q| q.contest.take()) {
            self.contest_save(id, given, None);
        }
    }

    /// Nei risultati (anche di una simulazione): la sessione è già salvata, si ricalcola.
    pub(super) fn contest_result_ask(&mut self, k: usize) {
        let Some(s) = &self.results else { return };
        let Some(it) = s.items.get(k) else { return };
        let Some(given) = it.given.as_deref().map(str::trim).filter(|g| !g.is_empty()) else { return };
        if it.correct == Some(true)
            || self.rejected.accepts(&it.id, given)
            || !contest::can_contest(&self.content, &it.id, given)
        {
            return;
        }
        let (id, given, session) = (it.id.clone(), given.to_string(), Some(s.id.clone()));
        self.open_dialog(
            Dialog::Contest { id, given, session },
            "La tua risposta era giusta?",
            "Conta giusta da ora, anche nelle prove già fatte. Se al controllo non va bene, torna sbagliata.",
            "Conta giusta",
        );
    }

    pub(super) fn contest_confirm(&mut self, id: String, given: String, session: Option<String>) {
        // «N risposte veloci, sbagliate» contava anche questa
        self.rush_line = None;
        if self.contest_save(id, given.clone(), session) {
            self.toast(format!("«{given}» accettata: conta giusta"));
        }
    }

    fn contest_save(&mut self, id: String, given: String, session: Option<String>) -> bool {
        let now = Utc::now();
        let answer = self.content.question(&id).map(|q| q.correct_text()).unwrap_or_default();
        let fb = Feedback {
            schema: 1,
            id: Feedback::new_id(now),
            created_at: now,
            kind: contest::KIND.into(),
            category: "domanda".into(),
            session,
            context: format!("Completamento contestato: «{given}» invece di «{answer}»"),
            item: Some(id.clone()),
            given: Some(given.clone()),
            rating: None,
            text: String::new(),
            app_version: APP_VERSION.into(),
        };
        if let Err(e) = self.store.record_feedback(&fb) {
            self.toast(format!("Risposta non salvata: {e}"));
            return false;
        }
        // il quiz in corso ha una copia delle domande: la risposta vale subito anche lì
        if let Some(q) = &mut self.quiz {
            for question in q.questions.iter_mut().filter(|x| x.id == id) {
                if !question.answers.contains(&given) {
                    question.answers.push(given.clone());
                }
            }
        }
        self.reload_progress();
        if let Some(s) = &self.results {
            let sid = s.id.clone();
            if let Some(fresh) = self.sessions.iter().find(|x| x.id == sid).cloned() {
                self.refresh_results(fresh);
            }
        }
        if self.quiz.is_some() {
            self.render_question();
        }
        self.refresh_feedback();
        self.refresh_all();
        self.start_sync(false);
        true
    }
}
