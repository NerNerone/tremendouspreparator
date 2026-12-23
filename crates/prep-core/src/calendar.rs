//! Calendario comune: che cosa c'è da studiare ogni giorno, sommando i piani di tutti gli esami.
//!
//! Di ogni esame si tengono solo le righe (giorno, argomento, minuti): il contenuto si carica, si
//! legge e si lascia, un esame alla volta. Per cambiare il piano di un esame servono l'archivio e
//! il contenuto di *quell'* esame: con un altro contenuto gli argomenti sparirebbero
//! (vedi [`Schedule::sanitize`]).

use crate::content::Content;
use crate::plan::done_on;
use crate::progress::History;
use crate::schedule::{day_key, PlanItem, Schedule};
use chrono::{Duration, NaiveDate};
use std::collections::BTreeMap;

/// Secondi a domanda quando non c'è ancora un ritmo vero.
pub const SECS: f64 = 90.0;
/// Giorni di studio nelle ultime 4 settimane perché la media dica quante ore si hanno.
const USUAL_DAYS: usize = 8;
/// Oltre questi giorni tra due appelli non c'è niente da dire.
const NEAR: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Topic,
    Review,
    Sim,
}

/// Una cosa da fare in un giorno.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub what: What,
    /// id dell'argomento (vuoto per ripasso e simulazione)
    pub topic: String,
    pub name: String,
    pub questions: u32,
    pub minutes: u32,
    /// solo per i giorni passati e oggi: le domande sono state fatte
    pub done: bool,
}

pub type Days = BTreeMap<NaiveDate, Vec<Item>>;

/// Ritmo di un esame, dalla media delle risposte cronometrate.
pub fn pace(avg_secs: f64) -> f64 {
    if avg_secs > 5.0 {
        avg_secs.min(240.0)
    } else {
        SECS
    }
}

fn minutes(questions: u32, secs: f64) -> u32 {
    (questions as f64 * secs / 60.0).round() as u32
}

/// Le righe del piano di un esame da `from` in poi, con il suo ritmo `secs`.
pub fn days(content: &Content, s: &Schedule, h: &History, secs: f64, from: NaiveDate, today: NaiveDate) -> Days {
    let mut out = Days::new();
    for (k, p) in &s.days {
        let Some(d) = crate::agenda::day(k).filter(|d| *d >= from) else { continue };
        let done = if d <= today { done_on(content, h, d) } else { Default::default() };
        let mut v: Vec<Item> = p
            .topics
            .iter()
            .map(|i| Item {
                what: What::Topic,
                topic: i.topic.clone(),
                name: content.topic(&i.topic).map_or_else(|| i.topic.clone(), |t| t.name.clone()),
                questions: i.questions,
                minutes: minutes(i.questions, secs),
                done: done.get(&i.topic).copied().unwrap_or(0) >= i.questions,
            })
            .collect();
        let other = |what, name: &str, questions, minutes| Item {
            what,
            topic: String::new(),
            name: name.into(),
            questions,
            minutes,
            done: false,
        };
        if p.review > 0 {
            v.push(other(What::Review, "Ripasso", p.review, minutes(p.review, secs)));
        }
        if p.sim {
            let m = content.syllabus.as_ref().map_or(0, |s| s.exam.minutes);
            v.push(other(What::Sim, "Simulazione", 0, m));
        }
        if !v.is_empty() {
            out.insert(d, v);
        }
    }
    out
}

/// Minuti previsti in un giorno (di un esame).
pub fn planned(days: &Days, d: NaiveDate) -> u32 {
    days.get(&d).map_or(0, |v| v.iter().map(|i| i.minutes).sum())
}

/// Sposta un argomento da un giorno a un altro: tutto, o metà con `half` (almeno una domanda
/// resta e almeno una va). `false` se non c'è o i giorni sono gli stessi.
pub fn shift(s: &mut Schedule, topic: &str, from: NaiveDate, to: NaiveDate, half: bool) -> bool {
    if from == to {
        return false;
    }
    let Some(day) = s.days.get_mut(&day_key(from)) else { return false };
    let Some(i) = day.topics.iter().position(|i| i.topic == topic) else { return false };
    let q = day.topics[i].questions;
    let go = if half { q / 2 } else { q };
    if go == 0 {
        return false;
    }
    let item = PlanItem { questions: go, ..day.topics[i].clone() };
    if go == q {
        day.topics.remove(i);
    } else {
        day.topics[i].questions = q - go;
    }
    let dest = s.days.entry(day_key(to)).or_default();
    dest.rest = false;
    match dest.topics.iter_mut().find(|x| x.topic == item.topic) {
        Some(x) => x.questions += item.questions,
        None => dest.topics.push(item),
    }
    true
}

/// Minuti al giorno (lunedì..domenica) dal cronometro delle ultime 4 settimane; niente finché i
/// giorni di studio sono pochi.
pub fn usual(secs_on: impl Fn(NaiveDate) -> u64, today: NaiveDate) -> Option<[u32; 7]> {
    use chrono::Datelike;
    let past: Vec<(usize, u64)> = (1..=28)
        .map(|k| today - Duration::days(k))
        .map(|d| (d.weekday().num_days_from_monday() as usize, secs_on(d)))
        .collect();
    if past.iter().filter(|(_, s)| *s >= 300).count() < USUAL_DAYS {
        return None;
    }
    let mut out = [0u32; 7];
    for (i, o) in out.iter_mut().enumerate() {
        let tot: u64 = past.iter().filter(|(w, _)| *w == i).map(|(_, s)| *s).sum();
        *o = (tot as f64 / 60.0 / 4.0 / 5.0).round() as u32 * 5;
    }
    Some(out)
}

/// Appelli vicini di esami diversi, in ordine: (primo, secondo, giorni in mezzo). `calls` = nome e
/// giorno dell'appello a cui si punta di ogni esame. 0 = lo stesso giorno.
pub fn near(calls: &[(String, NaiveDate)]) -> Vec<(String, String, i64)> {
    let mut v = calls.to_vec();
    v.sort_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0)));
    v.windows(2)
        .map(|w| (w[0].0.clone(), w[1].0.clone(), (w[1].1 - w[0].1).num_days()))
        .filter(|(_, _, n)| *n <= NEAR)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::PlanDay;

    fn d(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, n).unwrap()
    }

    fn plan() -> Schedule {
        let mut s: Schedule = serde_json::from_str(r#"{"updated_at":"2027-01-01T00:00:00Z"}"#).unwrap();
        let item = |t: &str, q| PlanItem { topic: t.into(), questions: q, why: "perché".into() };
        let day = PlanDay { topics: vec![item("a", 21), item("b", 10)], review: 4, ..Default::default() };
        s.days.insert(day_key(d(15)), day);
        s.days.insert(day_key(d(16)), PlanDay { topics: vec![item("a", 5)], ..Default::default() });
        s.days.insert(day_key(d(17)), PlanDay { rest: true, ..Default::default() });
        s
    }

    fn q(s: &Schedule, n: u32, t: &str) -> u32 {
        s.day(d(n)).and_then(|p| p.topics.iter().find(|i| i.topic == t)).map_or(0, |i| i.questions)
    }

    #[test]
    fn shift_keeps_every_question() {
        let tot = |s: &Schedule| s.days.values().flat_map(|p| &p.topics).map(|i| i.questions).sum::<u32>();
        let mut s = plan();
        let before = tot(&s);
        assert!(shift(&mut s, "a", d(15), d(16), false));
        assert_eq!((q(&s, 15, "a"), q(&s, 16, "a"), tot(&s)), (0, 26, before));
        assert!(shift(&mut s, "b", d(15), d(17), true));
        assert_eq!((q(&s, 15, "b"), q(&s, 17, "b"), tot(&s)), (5, 5, before));
        assert!(!s.day(d(17)).unwrap().rest);
        // giorno nuovo, argomento che non c'è, stesso giorno
        assert!(shift(&mut s, "b", d(15), d(20), false));
        assert_eq!(q(&s, 20, "b"), 5);
        assert!(!shift(&mut s, "b", d(15), d(20), false));
        assert!(!shift(&mut s, "a", d(16), d(16), false));
        assert_eq!(tot(&s), before);
    }

    #[test]
    fn one_question_cannot_be_halved() {
        let mut s = plan();
        s.days.get_mut(&day_key(d(16))).unwrap().topics[0].questions = 1;
        assert!(!shift(&mut s, "a", d(16), d(18), true));
        assert_eq!(q(&s, 16, "a"), 1);
    }

    #[test]
    fn days_use_the_pace_of_the_exam() {
        let c = Content::default();
        let v = days(&c, &plan(), &History::default(), 120.0, d(16), d(10));
        assert_eq!(v.keys().copied().collect::<Vec<_>>(), vec![d(16)]);
        let v = days(&c, &plan(), &History::default(), 60.0, d(1), d(16));
        assert_eq!(planned(&v, d(15)), 35);
        assert!(v[&d(15)].iter().all(|i| !i.done));
        assert_eq!((pace(0.0), pace(60.0), pace(900.0)), (SECS, 60.0, 240.0));
    }

    #[test]
    fn usual_needs_enough_days() {
        let some = |n: i64| usual(move |x| if (d(29) - x).num_days() <= n { 3600 } else { 0 }, d(29));
        assert_eq!(some(7), None);
        assert_eq!(some(28), Some([60; 7]));
    }

    #[test]
    fn near_calls() {
        let c = |n: &str, x| (n.to_string(), d(x));
        assert_eq!(
            near(&[c("Bio", 26), c("Chi", 21), c("Dir", 8), c("Fis", 26)]),
            vec![("Chi".into(), "Bio".into(), 5), ("Bio".into(), "Fis".into(), 0)]
        );
    }
}
