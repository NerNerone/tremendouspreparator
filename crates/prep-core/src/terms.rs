//! Mazzo «Termini da fissare»: si costruisce da solo con i completamenti a parole (non quelli
//! numerici) sbagliati, saltati o segnati «Non lo sapevo» negli ultimi [`DAYS`] giorni, più quelli
//! messi a mano con «Aggiungi ai termini». Davanti la frase con lo spazio, dietro la risposta e la
//! prima frase della spiegazione. Una carta esce dal mazzo dopo [`KNOWN_TO_LEAVE`] «Lo so» dati
//! dopo l'ultimo errore (o l'ultima aggiunta a mano); un errore nuovo la rimette dentro.

use crate::content::Content;
use crate::model::QKind;
use crate::progress::History;
use chrono::{DateTime, Duration, Utc};

/// Giorni di errori che entrano nel mazzo.
pub const DAYS: i64 = 7;
/// «Lo so» che servono per togliere una carta.
pub const KNOWN_TO_LEAVE: usize = 2;
/// Termini che servono perché la Home inviti a ripassarli.
pub const HOME_MIN: usize = 5;
/// Durata del ripasso breve dalla Home e dalla pagina Flashcard (secondi).
pub const SHORT_SECS: u64 = 300;

/// Perché una carta è nel mazzo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// risposta sbagliata
    Wrong,
    /// saltata (nessuna risposta)
    Skipped,
    /// «Non lo so» o errore segnato «Non lo sapevo»
    Gap,
    /// messa a mano con «Aggiungi ai termini»
    Mark,
}

/// Una carta del mazzo.
#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    /// id della domanda
    pub id: String,
    pub why: Why,
    /// quando è entrata (ultimo errore o ultima aggiunta a mano)
    pub since: DateTime<Utc>,
    /// «Lo so» dati da allora
    pub known: usize,
}

/// Il mazzo adesso: dalla carta entrata più di recente.
pub fn deck(content: &Content, h: &History, now: DateTime<Utc>) -> Vec<Term> {
    let from = now - Duration::days(DAYS);
    let mut out: Vec<Term> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let ids = h.questions.keys().chain(h.term_marks.keys());
    for id in ids {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(q) = content.question(id) else { continue };
        if q.kind != QKind::Fill || q.numeric.is_some() {
            continue;
        }
        // ultimo errore negli ultimi giorni
        let err = h
            .questions
            .get(id)
            .and_then(|v| v.iter().rev().find(|a| a.score < 1.0 && a.at >= from && a.at <= now))
            .map(|a| {
                let why = if a.dontknow || a.why.as_deref() == Some("lacuna") {
                    Why::Gap
                } else if a.skipped {
                    Why::Skipped
                } else {
                    Why::Wrong
                };
                (a.at, why)
            });
        let mark = h.term_marks.get(id).map(|&t| (t, Why::Mark));
        let entry = match (err, mark) {
            (Some(e), Some(m)) => Some(if m.0 > e.0 { m } else { e }),
            (e, m) => e.or(m),
        };
        let Some((since, why)) = entry else { continue };
        let known = h.term_grades.get(id).map_or(0, |g| g.iter().filter(|(t, v)| *t > since && *v >= 2).count());
        if known >= KNOWN_TO_LEAVE {
            continue;
        }
        out.push(Term { id: id.clone(), why, since, known });
    }
    out.sort_by(|a, b| b.since.cmp(&a.since).then_with(|| a.id.cmp(&b.id)));
    out
}

/// La prima frase di una spiegazione (fino al primo punto seguito da uno spazio, o tutta).
pub fn first_sentence(text: &str) -> String {
    let t = text.trim();
    let b = t.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        if matches!(c, b'.' | b'!' | b'?') && b.get(i + 1).is_none_or(|n| n.is_ascii_whitespace()) {
            // «es.», «p.»: abbreviazioni corte non chiudono la frase
            let word = t[..i].split_whitespace().next_back().unwrap_or("");
            if c == b'.' && i + 1 < b.len() && word.chars().count() <= 2 && word.chars().all(|ch| ch.is_alphabetic()) {
                continue;
            }
            return t[..=i].to_string();
        }
    }
    t.to_string()
}

/// Etichetta in alto sulla carta: perché è nel mazzo e quando.
pub fn kicker(t: &Term, now: DateTime<Utc>) -> String {
    let days = (now.with_timezone(&chrono::Local).date_naive() - t.since.with_timezone(&chrono::Local).date_naive())
        .num_days();
    let when = match days {
        d if d <= 0 => "oggi".to_string(),
        1 => "ieri".to_string(),
        d => format!("{d} giorni fa"),
    };
    let what = match t.why {
        Why::Wrong => format!("sbagliata {when}"),
        Why::Skipped => format!("saltata {when}"),
        Why::Gap => format!("non la sapevi {when}"),
        Why::Mark => format!("aggiunta {when}"),
    };
    format!("{} · completamento", what).to_uppercase()
}

/// Qualcuna delle carte viene da ieri (per l'invito in Home).
pub fn any_from_yesterday(deck: &[Term], now: DateTime<Utc>) -> bool {
    let today = now.with_timezone(&chrono::Local).date_naive();
    deck.iter().any(|t| (today - t.since.with_timezone(&chrono::Local).date_naive()).num_days() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Item, Session, SessionKind};

    fn content() -> Content {
        let syl = r#"{"schema":1,"id":"t","title":"T","exam":{"questions":3,"mcq":1,"fill":2,"options":5,"minutes":10,
            "correct":1.0,"wrong":-0.1,"omitted":0.0,"pass":2.0},
            "subjects":[{"id":"bio","name":"Bio","units":[{"id":"bio-u1","n":1,"name":"U","cfu":1.0,"topics":[{"id":"t","name":"T"}]}]}]}"#;
        let qs = r#"{"schema":1,"questions":[
            {"id":"f1","topic":"t","type":"fill","text":"La fermentazione ___ produce lattato.","answers":["lattica"],"explanation":"Senza ossigeno il piruvato diventa lattato. Poi si vede."},
            {"id":"f2","topic":"t","type":"fill","text":"Il ___ è il centro della cellula.","answers":["nucleo"],"explanation":"x"},
            {"id":"n1","topic":"t","type":"fill","text":"Quanto fa 2+2?","numeric":{"value":4,"tolerance":0},"explanation":"x"},
            {"id":"m1","topic":"t","type":"mcq","text":"?","options":["a","b","c","d","e"],"answer":0,"explanation":"x"}]}"#;
        let c = Content::from_files([("content/syllabus.json", syl), ("content/questions/a.json", qs)]);
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        c
    }

    fn item(id: &str, correct: Option<bool>, given: Option<&str>) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": id, "topic": "t", "kind": "q", "given": given, "correct": correct, "secs": 5
        }))
        .unwrap()
    }

    fn sess(kind: SessionKind, at: DateTime<Utc>, items: Vec<Item>) -> Session {
        let mut s: Session = serde_json::from_value(serde_json::json!({
            "schema": 1, "id": format!("s{}", at.timestamp()), "kind": "practice",
            "started_at": at, "ended_at": at, "app_version": "t", "device": "t", "items": []
        }))
        .unwrap();
        s.kind = kind;
        s.items = items;
        s
    }

    fn grade(id: &str, g: u8) -> Item {
        let mut it = item(id, None, None);
        it.kind = "term".into();
        it.grade = Some(g);
        it
    }

    #[test]
    fn wrong_fills_of_the_last_week_until_known_twice() {
        let c = content();
        let now = Utc::now();
        let d = |days: i64| now - Duration::days(days);
        let mut ss = vec![
            // sbagliate: un completamento a parole, uno numerico, una crocetta
            sess(
                SessionKind::Practice,
                d(1),
                vec![
                    item("f1", Some(false), Some("lattico")),
                    item("n1", Some(false), Some("5")),
                    item("m1", Some(false), Some("B")),
                ],
            ),
            // troppo vecchio
            sess(SessionKind::Practice, d(9), vec![item("f2", Some(false), Some("nucleolo"))]),
        ];
        let h = crate::progress::build_history(&ss);
        let dk = deck(&c, &h, now);
        assert_eq!(dk.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["f1"]);
        assert_eq!(dk[0].why, Why::Wrong);
        assert!(kicker(&dk[0], now).starts_with("SBAGLIATA"));
        // un «Lo so» non basta, due sì; «Quasi» non conta
        ss.push(sess(SessionKind::Terms, d(0) - Duration::minutes(30), vec![grade("f1", 2), grade("f1", 1)]));
        assert_eq!(deck(&c, &crate::progress::build_history(&ss), now)[0].known, 1);
        ss.push(sess(SessionKind::Terms, d(0) - Duration::minutes(10), vec![grade("f1", 2)]));
        let h = crate::progress::build_history(&ss);
        assert!(deck(&c, &h, now).is_empty());
        // i termini non cambiano padronanza: niente tentativi in più sulla domanda
        assert_eq!(h.questions["f1"].len(), 1);
        assert_eq!(h.drill.len(), 3);
        // un errore nuovo la rimette dentro
        ss.push(sess(SessionKind::Review, d(0) - Duration::minutes(5), vec![item("f1", None, None)]));
        let dk = deck(&c, &crate::progress::build_history(&ss), now);
        assert_eq!((dk.len(), dk[0].known), (1, 0));
    }

    #[test]
    fn marked_by_hand_even_if_right_and_old() {
        let c = content();
        let now = Utc::now();
        let mut it = item("f2", Some(true), Some("nucleo"));
        it.term = true;
        let ss = vec![sess(SessionKind::Practice, now - Duration::days(20), vec![it])];
        let h = crate::progress::build_history(&ss);
        let dk = deck(&c, &h, now);
        assert_eq!(dk.len(), 1);
        assert_eq!(dk[0].why, Why::Mark);
        // la risposta giusta resta giusta
        assert_eq!(h.questions["f2"][0].score, 1.0);
    }

    #[test]
    fn gap_and_sentences() {
        let c = content();
        let now = Utc::now();
        let mut it = item("f1", Some(false), None);
        it.dontknow = true;
        let h = crate::progress::build_history(&[sess(SessionKind::Practice, now, vec![it])]);
        assert_eq!(deck(&c, &h, now)[0].why, Why::Gap);
        assert_eq!(
            first_sentence("Senza ossigeno il piruvato diventa lattato. Poi si vede."),
            "Senza ossigeno il piruvato diventa lattato."
        );
        assert_eq!(first_sentence("Vedi es. il caso 2. Altro."), "Vedi es. il caso 2.");
        assert_eq!(first_sentence("Niente punto"), "Niente punto");
        assert_eq!(first_sentence("Valore 3.5 circa. Poi."), "Valore 3.5 circa.");
        assert_eq!(first_sentence("Vedi\u{00A0}fig. 1"), "Vedi\u{00A0}fig.");
        assert_eq!(first_sentence("Vedi\u{00A0}p. 1"), "Vedi\u{00A0}p. 1");
        assert_eq!(first_sentence("Valore 10\u{2009}m. Altro."), "Valore 10\u{2009}m. Altro.");
    }
}
