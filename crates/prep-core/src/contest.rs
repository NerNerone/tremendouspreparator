//! Completamenti contestati: «la mia risposta era giusta».
//!
//! Quando l'utente contesta la correzione di un completamento, l'app salva un feedback
//! (`kind: "contest"`, `item` = id della domanda, `given` = risposta data). Finché la
//! revisione (AI o persona) non lo respinge in `progress/feedback_status.json`:
//! - la risposta è accettata per quella domanda, d'ora in poi e su tutti i propri
//!   dispositivi (il feedback viaggia con i progressi);
//! - le sessioni già salvate che la contenevano la contano giusta (punteggio ricalcolato).
//!
//! Se il revisore la aggiunge al pacchetto, il feedback resta valido e non cambia nulla;
//! se la respinge (`non applicabile`, `respinto`…) la risposta torna sbagliata ovunque.
//! Le sessioni restano immutabili: la correzione si applica quando vengono lette.

use crate::answer::{compact, is_correct, normalize, Given};
use crate::content::Content;
use crate::feedback::{Feedback, FeedbackStatus};
use crate::model::{ExamRules, QKind};
use crate::session::Session;
use std::collections::BTreeMap;

pub const KIND: &str = "contest";

/// Stato di revisione che respinge una contestazione.
pub fn rejected(status: &str) -> bool {
    let s = status.trim().to_lowercase();
    s == "non applicabile" || s.starts_with("respint") || s.starts_with("rifiutat")
}

/// Solo i completamenti a risposta testuale si possono contestare (i numerici hanno già una
/// tolleranza, le multiple hanno una sola opzione giusta).
pub fn contestable(content: &Content, id: &str) -> bool {
    content.question(id).is_some_and(|q| q.kind == QKind::Fill && q.numeric.is_none())
}

/// Risposte accettate per contestazione, per id di domanda.
#[derive(Debug, Clone, Default)]
pub struct Accepted(pub BTreeMap<String, Vec<String>>);

impl Accepted {
    pub fn from_feedback(list: &[Feedback], status: &FeedbackStatus) -> Self {
        Self::collect(list, status, false)
    }

    /// Le risposte contestate e respinte al controllo: non si possono contestare di nuovo.
    pub fn rejected_in(list: &[Feedback], status: &FeedbackStatus) -> Self {
        Self::collect(list, status, true)
    }

    fn collect(list: &[Feedback], status: &FeedbackStatus, no: bool) -> Self {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for f in list.iter().filter(|f| f.kind == KIND) {
            let (Some(id), Some(given)) = (&f.item, &f.given) else { continue };
            if given.trim().is_empty() || status.items.get(&f.id).is_some_and(|r| rejected(&r.status)) != no {
                continue;
            }
            let v = map.entry(id.clone()).or_default();
            if !v.iter().any(|x| same(x, given)) {
                v.push(given.trim().to_string());
            }
        }
        Accepted(map)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// La risposta `given` alla domanda `id` è stata accettata per contestazione.
    pub fn accepts(&self, id: &str, given: &str) -> bool {
        self.0.get(id).is_some_and(|v| v.iter().any(|x| same(x, given)))
    }

    /// Aggiunge le risposte accettate ai completamenti testuali del contenuto, così la
    /// correzione le riconosce (quiz, simulazioni, ripassi).
    pub fn apply_to_content(&self, content: &mut Content) {
        for (id, list) in &self.0 {
            let Some(q) = content.question_mut(id) else { continue };
            if q.kind != QKind::Fill || q.numeric.is_some() {
                continue;
            }
            for g in list {
                if !q.answers.iter().any(|a| same(a, g)) {
                    q.answers.push(g.clone());
                }
            }
        }
    }

    /// Le risposte accettate diventano giuste nelle sessioni già salvate; il punteggio delle
    /// sessioni toccate viene ricalcolato con le regole d'esame. Restituisce quante risposte
    /// ha cambiato.
    pub fn apply_to_sessions(&self, sessions: &mut [Session], content: &Content, rules: &ExamRules) -> usize {
        if self.is_empty() {
            return 0;
        }
        let mut changed = 0;
        for s in sessions.iter_mut() {
            let mut touched = false;
            for it in s.items.iter_mut().filter(|i| i.kind == "q" && i.correct == Some(false)) {
                let Some(g) = it.given.as_deref() else { continue };
                if !self.accepts(&it.id, g) || !contestable(content, &it.id) {
                    continue;
                }
                it.correct = Some(true);
                it.contested = true;
                touched = true;
                changed += 1;
            }
            if touched && s.score.is_some() {
                let keep = s.score.as_ref().and_then(|x| x.passed).is_some();
                s.rescore(content, rules, keep);
            }
        }
        changed
    }
}

/// Stessa risposta a meno di maiuscole, accenti, spazi e trattini (come la correzione).
fn same(a: &str, b: &str) -> bool {
    let (na, nb) = (normalize(a), normalize(b));
    na == nb || (!compact(&na).is_empty() && compact(&na) == compact(&nb))
}

/// Si può contestare: completamento testuale, risposta data e giudicata sbagliata.
pub fn can_contest(content: &Content, id: &str, given: &str) -> bool {
    let Some(q) = content.question(id) else { return false };
    contestable(content, id) && !given.trim().is_empty() && !is_correct(q, &Given::Text(given.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feedback::FeedbackReply;
    use crate::session::{score_items, Item, SessionKind};
    use chrono::Utc;

    fn content() -> Content {
        let syl = r#"{"schema":1,"id":"t","title":"T","exam":{"questions":3,"mcq":1,"fill":2,"options":5,"minutes":10,
            "correct":1.0,"wrong":-0.1,"omitted":0.0,"pass":2.0},
            "subjects":[{"id":"bio","name":"Bio","units":[{"id":"bio-u1","n":1,"name":"U","cfu":1.0,"topics":[{"id":"bio-u1-t1","name":"T"}]}]}]}"#;
        let qs = r#"{"schema":1,"questions":[
            {"id":"f1","type":"fill","text":"un ____ di prova","answers":["incrocio"],"topic":"bio-u1-t1","explanation":"x"},
            {"id":"n1","type":"fill","text":"quanto?","numeric":{"value":2.0,"tolerance":0.01},"topic":"bio-u1-t1","explanation":"x"},
            {"id":"m1","type":"mcq","text":"?","options":["a","b","c","d","e"],"answer":0,"topic":"bio-u1-t1","explanation":"x"}]}"#;
        Content::from_files([("content/syllabus.json", syl), ("content/questions/q.json", qs)])
    }

    fn fb(id: &str, item: &str, given: &str) -> Feedback {
        Feedback {
            schema: 1,
            id: id.into(),
            created_at: Utc::now(),
            kind: KIND.into(),
            category: "domanda".into(),
            session: None,
            context: String::new(),
            item: Some(item.into()),
            given: Some(given.into()),
            rating: None,
            text: String::new(),
            app_version: String::new(),
        }
    }

    fn item(id: &str, given: Option<&str>, correct: bool) -> Item {
        Item {
            id: id.into(),
            topic: "bio-u1-t1".into(),
            kind: "q".into(),
            given: given.map(String::from),
            correct: Some(correct),
            unsure: false,
            grade: None,
            flag: None,
            secs: 10,
            note: None,
            dontknow: false,
            typo: false,
            term: false,
            skip_read: false,
            read_secs: 0,
            why: None,
            contested: false,
        }
    }

    fn exam(items: Vec<Item>) -> Session {
        let rules = content().syllabus().exam.clone();
        let mut sc = score_items(&items, rules.correct, rules.wrong, rules.omitted);
        sc.passed = Some(sc.points >= rules.pass);
        Session {
            schema: 1,
            id: "s".into(),
            kind: SessionKind::Exam,
            subject: None,
            unit: None,
            started_at: Utc::now(),
            ended_at: Utc::now(),
            app_version: String::new(),
            device: String::new(),
            items,
            score: Some(sc),
            weights: Default::default(),
            scores: Default::default(),
            minutes: None,
        }
    }

    #[test]
    fn accepted_answer_counts_from_now_on() {
        let mut c = content();
        assert!(c.syllabus.is_some());
        let q = c.question("f1").unwrap().clone();
        assert!(!is_correct(&q, &Given::Text("test cross".into())));
        assert!(can_contest(&c, "f1", "test cross"));
        let acc = Accepted::from_feedback(&[fb("a", "f1", "Test Cross")], &FeedbackStatus::default());
        acc.apply_to_content(&mut c);
        let q = c.question("f1").unwrap();
        assert!(is_correct(q, &Given::Text("test cross".into())));
        assert!(is_correct(q, &Given::Text("TESTCROSS".into())));
        assert!(is_correct(q, &Given::Text("incrocio".into())));
        assert!(!is_correct(q, &Given::Text("reincrocio".into())));
        assert!(!can_contest(&c, "f1", "test cross"));
        assert_eq!(q.correct_text(), "incrocio", "la risposta mostrata resta quella del pacchetto");
    }

    #[test]
    fn not_contestable() {
        let c = content();
        assert!(!can_contest(&c, "n1", "3"), "numerica");
        assert!(!can_contest(&c, "m1", "B"), "multipla");
        assert!(!can_contest(&c, "f1", "incrocio"), "già giusta");
        assert!(!can_contest(&c, "f1", "  "), "vuota");
        assert!(!can_contest(&c, "zz", "x"), "domanda sconosciuta");
        // un feedback su domande non testuali non cambia nulla
        let mut c2 = content();
        let acc = Accepted::from_feedback(&[fb("a", "n1", "3"), fb("b", "m1", "B")], &FeedbackStatus::default());
        acc.apply_to_content(&mut c2);
        assert_eq!(c2.question("n1").unwrap().answers.len(), 0);
        let mut s = vec![exam(vec![item("n1", Some("3"), false), item("m1", Some("B"), false)])];
        assert_eq!(acc.apply_to_sessions(&mut s, &c2, &c2.syllabus().exam.clone()), 0);
    }

    #[test]
    fn rescores_saved_sessions() {
        let c = content();
        let rules = c.syllabus().exam.clone();
        let mut s = vec![exam(vec![
            item("f1", Some("Test  cross"), false),
            item("m1", Some("A"), true),
            item("n1", None, false),
        ])];
        assert!(!s[0].score.as_ref().unwrap().passed.unwrap());
        let acc = Accepted::from_feedback(&[fb("a", "f1", "test cross")], &FeedbackStatus::default());
        assert_eq!(acc.apply_to_sessions(&mut s, &c, &rules), 1);
        let sc = s[0].score.as_ref().unwrap();
        assert_eq!((sc.correct, sc.wrong, sc.omitted), (2, 0, 1));
        assert!((sc.points - 2.0).abs() < 1e-9);
        assert_eq!(sc.passed, Some(true));
        assert!(s[0].items[0].contested);
        // seconda applicazione: niente da cambiare
        assert_eq!(acc.apply_to_sessions(&mut s, &c, &rules), 0);
    }

    #[test]
    fn rejected_contest_is_ignored() {
        let c = content();
        let rules = c.syllabus().exam.clone();
        let mut st = FeedbackStatus::default();
        for (id, status) in [("a", "non applicabile"), ("b", "Respinto"), ("c", "integrato"), ("d", "letto")] {
            st.items.insert(id.into(), FeedbackReply { status: status.into(), reply: String::new(), updated_at: None });
        }
        let list =
            [fb("a", "f1", "x1"), fb("b", "f1", "x2"), fb("c", "f1", "x3"), fb("d", "f1", "x4"), fb("e", "f1", "x5")];
        let acc = Accepted::from_feedback(&list, &st);
        assert!(!acc.accepts("f1", "x1") && !acc.accepts("f1", "x2"));
        assert!(acc.accepts("f1", "x3") && acc.accepts("f1", "x4") && acc.accepts("f1", "X5"));
        let mut s = vec![exam(vec![item("f1", Some("x1"), false)])];
        assert_eq!(acc.apply_to_sessions(&mut s, &c, &rules), 0);
        assert_eq!(s[0].score.as_ref().unwrap().wrong, 1);
    }

    #[test]
    fn other_feedback_and_duplicates() {
        let mut list = vec![fb("a", "f1", "test cross"), fb("b", "f1", "Test Cross"), fb("c", "f1", "")];
        let mut general = fb("d", "f1", "altro");
        general.kind = "question".into();
        list.push(general);
        let acc = Accepted::from_feedback(&list, &FeedbackStatus::default());
        assert_eq!(acc.0.get("f1").map(|v| v.len()), Some(1));
        assert!(!acc.accepts("f1", "altro"));
        let mut c = content();
        acc.apply_to_content(&mut c);
        acc.apply_to_content(&mut c);
        assert_eq!(c.question("f1").unwrap().answers.len(), 2, "niente doppioni");
    }

    #[test]
    fn practice_session_keeps_no_pass_flag() {
        let c = content();
        let rules = c.syllabus().exam.clone();
        let mut s = exam(vec![item("f1", Some("test cross"), false)]);
        s.kind = SessionKind::Practice;
        s.score.as_mut().unwrap().passed = None;
        let mut v = vec![s];
        let acc = Accepted::from_feedback(&[fb("a", "f1", "test cross")], &FeedbackStatus::default());
        acc.apply_to_sessions(&mut v, &c, &rules);
        assert_eq!(v[0].score.as_ref().unwrap().passed, None);
        assert_eq!(v[0].score.as_ref().unwrap().correct, 1);
    }

    #[test]
    fn rejected_answers_are_kept_apart() {
        let list = [fb("a", "f1", "ibrido"), fb("b", "f1", "innesto")];
        let mut st = FeedbackStatus::default();
        st.items
            .insert("b".into(), FeedbackReply { status: "respinto".into(), reply: String::new(), updated_at: None });
        let (yes, no) = (Accepted::from_feedback(&list, &st), Accepted::rejected_in(&list, &st));
        assert!(yes.accepts("f1", "Ibrido") && !yes.accepts("f1", "innesto"));
        assert!(no.accepts("f1", "innesto") && !no.accepts("f1", "ibrido"));
    }
}
