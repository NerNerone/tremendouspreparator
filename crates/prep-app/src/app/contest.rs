//! «La mia risposta era giusta»: contestare la correzione di un completamento.
//! Logica in `prep_core::contest`; qui il dialogo, il salvataggio e l'aggiornamento della UI.

use super::*;
use prep_core::contest;

impl Ctrl {
    /// Nel quiz, dopo la conferma di un completamento giudicato sbagliato.
    pub(super) fn contest_quiz_ask(&mut self) {
        let Some(q) = &self.quiz else { return };
        if q.is_exam() {
            return;
        }
        let question = &q.questions[q.idx];
        let Given::Text(given) = &q.given[q.idx] else { return };
        let (id, given, answer) = (question.id.clone(), given.trim().to_string(), question.correct_text());
        if contest::can_contest(&self.content, &id, &given) {
            self.contest_ask(id, given, answer, None);
        }
    }

    /// Nei risultati (anche di una simulazione): la sessione è già salvata, si ricalcola.
    pub(super) fn contest_result_ask(&mut self, k: usize) {
        let Some(s) = &self.results else { return };
        let Some(it) = s.items.get(k) else { return };
        let Some(given) = it.given.as_deref().map(str::trim).filter(|g| !g.is_empty()) else { return };
        if it.correct == Some(true) || !contest::can_contest(&self.content, &it.id, given) {
            return;
        }
        let answer = self.content.question(&it.id).map(|q| q.correct_text()).unwrap_or_default();
        let (id, given, sid) = (it.id.clone(), given.to_string(), s.id.clone());
        self.contest_ask(id, given, answer, Some(sid));
    }

    fn contest_ask(&mut self, id: String, given: String, answer: String, session: Option<String>) {
        let text = format!(
            "«{given}» al posto di «{answer}».\n\n\
             • Conta giusta qui e nelle sessioni già salvate\n\
             • Accettata d'ora in poi, su tutti i tuoi dispositivi\n\
             • Segnalata per aggiungerla al pacchetto\n\n\
             Se alla revisione viene respinta, torna sbagliata."
        );
        self.open_dialog(Dialog::Contest { id, given, session }, "La tua risposta era giusta?", &text, "Contesta");
    }

    pub(super) fn contest_confirm(&mut self, id: String, given: String, session: Option<String>) {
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
            self.toast(format!("Contestazione non salvata: {e}"));
            return;
        }
        // il quiz in corso ha una copia delle domande: la risposta vale subito anche lì
        if let Some(q) = &mut self.quiz {
            for question in q.questions.iter_mut().filter(|x| x.id == id) {
                question.answers.push(given.clone());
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
        self.toast(format!("«{given}» accettata: conta giusta"));
    }
}
