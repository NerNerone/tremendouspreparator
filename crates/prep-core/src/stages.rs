//! Mappa a tappe: ogni argomento di un'unità è una tappa, con al massimo tre stelle.
//! 1 = argomento coperto, 2 = padronanza all'80%, 3 = ancora all'80% dopo almeno 7 giorni.
//! Le stelle prese non si perdono; nessuna tappa è chiusa.

use crate::content::Content;
use crate::progress::{strength, Attempt, History, CARD_WEIGHT, COVERAGE_TARGET};
use chrono::{DateTime, Duration, Local, NaiveDate, Utc};
use std::collections::HashMap;

/// Padronanza della seconda e della terza stella.
pub const GOOD: f64 = 0.8;
/// Giorni tra la seconda stella e la terza.
pub const AGAIN: i64 = 7;
/// Risposte in un giorno perché la terza stella dica qualcosa.
const PROOF: usize = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stage {
    pub stars: u8,
    /// da che giorno si può prendere la terza stella (solo con due)
    pub third_from: Option<NaiveDate>,
    /// domande da rivedere: con due o tre stelle, ma scesi sotto l'80%
    pub polish: u32,
    /// domande ancora da vedere per la prima stella
    pub first_in: u32,
}

/// Le risposte di un argomento: di ogni domanda o carta il peso e la storia.
fn banks<'a>(content: &'a Content, h: &'a History, topic: &'a str) -> Vec<(f64, &'a [Attempt])> {
    let none: &[Attempt] = &[];
    let q = content.questions.iter().filter(|q| q.topic == topic);
    let q = q.map(|q| (1.0, h.questions.get(&q.id).map_or(none, |v| v.as_slice())));
    let c = content.cards.iter().filter(|c| c.topic == topic);
    q.chain(c.map(|c| (CARD_WEIGHT, h.cards.get(&c.id).map_or(none, |v| v.as_slice())))).collect()
}

/// Copertura e padronanza alla fine di un giorno: la stima di [`crate::progress::auto_mastery`] con le sole risposte
/// date fino a lì.
fn at(banks: &[(f64, &[Attempt])], until: DateTime<Utc>) -> (f64, f64) {
    let bank: f64 = banks.iter().map(|b| b.0).sum();
    let (mut num, mut seen) = (0.0, 0.0);
    for (w, all) in banks {
        let n = all.iter().take_while(|a| a.at <= until).count();
        if n > 0 {
            num += w * strength(&all[..n]);
            seen += w;
        }
    }
    let target = COVERAGE_TARGET.min(bank);
    let coverage = if target > 0.0 { (seen / target).min(1.0) } else { 0.0 };
    (coverage, if seen > 0.0 { num / seen * coverage } else { 0.0 })
}

pub fn stage(content: &Content, h: &History, topic: &str) -> Stage {
    let banks = banks(content, h, topic);
    let mut times: Vec<DateTime<Utc>> = banks.iter().flat_map(|b| b.1).map(|a| a.at).collect();
    times.sort();
    let day = |t: &DateTime<Utc>| t.with_timezone(&Local).date_naive();
    let mut s = Stage::default();
    let mut second: Option<NaiveDate> = None;
    // un giorno alla volta, con la sua ultima risposta
    for run in times.chunk_by(|a, b| day(a) == day(b)) {
        let (Some(last), d) = (run.last(), day(&run[0])) else { continue };
        let (coverage, mastery) = at(&banks, *last);
        if coverage >= 1.0 {
            s.stars = s.stars.max(1);
        }
        if mastery >= GOOD {
            let from = *second.get_or_insert(d);
            s.stars = s.stars.max(2);
            if d - from >= Duration::days(AGAIN) && run.len() >= PROOF {
                s.stars = 3;
            }
        }
    }
    if s.stars == 0 {
        let bank: f64 = banks.iter().map(|b| b.0).sum();
        let seen: f64 = banks.iter().filter(|b| !b.1.is_empty()).map(|b| b.0).sum();
        s.first_in = (COVERAGE_TARGET.min(bank) - seen).max(0.0).ceil() as u32;
    }
    if s.stars == 2 {
        s.third_from = second.map(|d| d + Duration::days(AGAIN));
    }
    if s.stars >= 2 && times.last().is_some_and(|t| at(&banks, *t).1 < GOOD) {
        let weak = |q: &&crate::model::Question| {
            q.topic == topic && (h.last_wrong.contains(&q.id) || h.flagged.contains(&q.id))
        };
        s.polish = content.questions.iter().filter(weak).count() as u32;
    }
    s
}

/// Le tappe di tutti gli argomenti, in una passata sola (la vetrina).
pub fn all(content: &Content, h: &History) -> HashMap<String, Stage> {
    let mut part: HashMap<&str, Content> = HashMap::new();
    for q in &content.questions {
        // chi non ha risposte non ha stelle: basta sapere quanto pesa
        part.entry(q.topic.as_str()).or_default().questions.push(q.clone());
    }
    for c in &content.cards {
        part.entry(c.topic.as_str()).or_default().cards.push(c.clone());
    }
    let seen = |c: &Content| {
        c.questions.iter().any(|q| h.questions.contains_key(&q.id))
            || c.cards.iter().any(|x| h.cards.contains_key(&x.id))
    };
    part.into_iter().filter(|(_, c)| seen(c)).map(|(t, c)| (t.to_string(), stage(&c, h, t))).collect()
}

/// La coppa di un'unità: tutte le tappe a tre stelle. `Some(true)` se sono anche lucide.
pub fn cup(stages: &[Stage]) -> Option<bool> {
    let won = !stages.is_empty() && stages.iter().all(|s| s.stars == 3);
    won.then(|| stages.iter().all(|s| s.polish == 0))
}

/// La tappa consigliata tra `topics` (nell'ordine dell'unità): la prima senza due stelle, se no
/// quella da lucidare, se no la prima terza stella pronta. `None`: tutto fatto, tocca al gran finale.
pub fn next(stages: &[Stage], today: NaiveDate) -> Option<usize> {
    let find = |f: &dyn Fn(&Stage) -> bool| stages.iter().position(f);
    find(&|s| s.stars < 2)
        .or_else(|| find(&|s| s.polish > 0))
        .or_else(|| find(&|s| s.third_from.is_some_and(|d| d <= today)))
}

/// La riga sotto il nome della tappa.
pub fn line(s: &Stage, today: NaiveDate, questions: usize) -> String {
    use chrono::Datelike;
    match s {
        _ if questions == 0 => "Ancora senza domande".into(),
        Stage { polish: 1, .. } => "Da lucidare: 1 domanda".into(),
        Stage { polish: n, .. } if *n > 0 => format!("Da lucidare: {n} domande"),
        Stage { third_from: Some(d), .. } if *d > today => {
            const M: [&str; 12] = ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"];
            let from = if matches!(d.day(), 1 | 8 | 11) { "dall'" } else { "dal " };
            format!("Terza stella: torna {from}{} {}", d.day(), M[d.month0() as usize])
        }
        Stage { third_from: Some(_), .. } => "Terza stella: è ora".into(),
        Stage { stars: 3, .. } => "Te lo ricordi ancora".into(),
        Stage { stars: 0, first_in: 1, .. } => "Prima stella: ancora 1 domanda".into(),
        Stage { stars: 0, first_in: n, .. } if *n > 0 => format!("Prima stella: ancora {n} domande"),
        Stage { stars: 0, .. } => String::new(),
        _ => "Seconda stella: 80% giuste".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(days: &[(i64, &[f64])]) -> (Content, History) {
        let mut c = Content::default();
        for i in 0..6 {
            let q = format!(r#"{{"id":"q{i}","topic":"t","type":"mcq","text":"?","options":["x","y"],"answer":0}}"#);
            c.questions.push(serde_json::from_str(&q).unwrap());
        }
        let mut h = History::default();
        for (d, scores) in days {
            for (i, s) in scores.iter().enumerate() {
                let at = DateTime::from_timestamp(1_790_000_000 + d * 86_400 + i as i64 * 60, 0).unwrap();
                h.questions.entry(format!("q{i}")).or_default().push(Attempt { at, score: *s, ..Default::default() });
                if *s < 1.0 {
                    h.last_wrong.insert(format!("q{i}"));
                } else {
                    h.last_wrong.remove(&format!("q{i}"));
                }
            }
        }
        (c, h)
    }
    fn stars(days: &[(i64, &[f64])]) -> Stage {
        let (c, h) = world(days);
        stage(&c, &h, "t")
    }
    const ALL: &[f64] = &[1.0; 6];

    #[test]
    fn three_stars() {
        assert_eq!(stars(&[]).stars, 0);
        let s = stars(&[(0, &[1.0, 1.0])]);
        assert_eq!((s.stars, s.first_in), (0, 4), "due domande su sei: non è coperto");
        assert_eq!(line(&s, NaiveDate::default(), 6), "Prima stella: ancora 4 domande");
        assert_eq!(stars(&[(0, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0])]).stars, 1);
        let s = stars(&[(0, ALL)]);
        assert!(s.stars == 2 && s.third_from.is_some());
        // la terza non si compra in una sera, né con una risposta sola dopo una settimana
        assert_eq!(stars(&[(0, ALL), (3, ALL)]).stars, 2);
        assert_eq!(stars(&[(0, ALL), (8, &[1.0])]).stars, 2);
        assert_eq!(stars(&[(0, ALL), (7, ALL)]), Stage { stars: 3, ..Default::default() });
    }

    #[test]
    fn stars_stay_but_ask_for_polish() {
        let s = stars(&[(0, ALL), (7, ALL), (20, &[0.0, 0.0, 0.0, 0.0])]);
        assert_eq!((s.stars, s.polish), (3, 4));
        assert_eq!(line(&s, NaiveDate::default(), 6), "Da lucidare: 4 domande");
    }

    #[test]
    fn cup_needs_every_stage() {
        let done = Stage { stars: 3, ..Default::default() };
        assert_eq!(cup(&[]), None);
        assert_eq!(cup(&[done, Stage { stars: 2, ..done }]), None);
        assert_eq!(cup(&[done, done]), Some(true));
        assert_eq!(cup(&[done, Stage { polish: 2, ..done }]), Some(false));
        let (c, h) = world(&[(0, ALL), (7, ALL)]);
        assert_eq!(all(&c, &h).get("t"), Some(&stage(&c, &h, "t")));
        assert!(all(&c, &History::default()).is_empty());
    }

    #[test]
    fn next_stage_and_lines() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let two = |d: i64| Stage { stars: 2, third_from: Some(today + Duration::days(d)), polish: 0, first_in: 0 };
        let done = Stage { stars: 3, ..Default::default() };
        assert_eq!(next(&[done, two(2), Stage::default()], today), Some(2));
        assert_eq!(next(&[done, two(2), two(0)], today), Some(2));
        assert_eq!(next(&[done, two(2)], today), None);
        assert_eq!(line(&two(7), today, 6), "Terza stella: torna dal 30 dic");
        assert_eq!(line(&two(9), today, 6), "Terza stella: torna dall'1 gen");
        assert_eq!(line(&two(0), today, 6), "Terza stella: è ora");
    }
}
