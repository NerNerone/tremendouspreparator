//! Modello di stima dei progressi.
//!
//! Tutto è derivato dalle sessioni salvate in `progress/sessions/` (stesse regole
//! nell'app e nel tool `report`). Una valutazione esterna facoltativa
//! (`progress/assessment.json`, per esempio da una revisione) fornisce un "ancoraggio" per argomento: dopo la
//! revisione la stima riparte da quel valore e si aggiorna con le sole nuove prove.
//! Descrizione completa in `docs/MODELLO_PROGRESSI.md`.

use crate::content::Content;
use crate::session::{Session, SessionKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// peso (in "numero di prove") dell'ancoraggio AI
pub const ANCHOR_WEIGHT: f64 = 4.0;
/// quante domande diverse servono per considerare "coperto" un argomento
pub const COVERAGE_TARGET: f64 = 6.0;
/// una flashcard vale come mezza domanda
pub const CARD_WEIGHT: f64 = 0.5;
const RECENCY: [f64; 3] = [0.6, 0.3, 0.1];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Note {
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopicAssessment {
    /// padronanza 0..1 stimata dalla revisione
    pub mastery: f64,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Priority {
    pub topic: String,
    #[serde(default)]
    pub reason: String,
}

/// `progress/assessment.json` — valutazione esterna facoltativa (vedi `docs/MODELLO_PROGRESSI.md`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Assessment {
    pub schema: u32,
    pub generated_at: DateTime<Utc>,
    #[serde(default)]
    pub generated_by: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub subjects: BTreeMap<String, Note>,
    #[serde(default)]
    pub units: BTreeMap<String, Note>,
    #[serde(default)]
    pub topics: BTreeMap<String, TopicAssessment>,
    #[serde(default)]
    pub priorities: Vec<Priority>,
    #[serde(default)]
    pub plan: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Attempt {
    pub at: DateTime<Utc>,
    pub score: f64,
    pub grade: Option<u8>,
    pub unsure: bool,
    /// secondi fino alla risposta (0 = non misurato)
    pub secs: u32,
    /// secondi di lettura della correzione dopo la conferma (0 nelle sessioni di prima, dove la
    /// lettura è dentro `secs`)
    pub read_secs: u32,
    /// domande: «Non lo so», o un completamento sbagliato di uno o due caratteri (vedi
    /// [`Item::dont_know`]: chi distingue crocette e completamenti è [`compute`])
    pub dontknow: bool,
    pub short: bool,
    /// tipo di errore scelto dopo la risposta (vedi [`crate::session::WHY`])
    pub why: Option<String>,
    /// domanda saltata: nessuna risposta (e non «Non lo so»)
    pub skipped: bool,
}

/// Storia ricostruita da tutte le sessioni.
#[derive(Debug, Default, Clone)]
pub struct History {
    pub questions: HashMap<String, Vec<Attempt>>,
    pub cards: HashMap<String, Vec<Attempt>>,
    /// domande/flashcard attualmente segnalate come insicure
    pub flagged: HashSet<String>,
    /// domande la cui ultima risposta è sbagliata o omessa
    pub last_wrong: HashSet<String>,
    pub sessions: usize,
    pub last_activity: Option<DateTime<Utc>>,
    /// ripetizioni (sessioni `drill`) e ripassi dei termini (sessioni `terms`): solo il tempo di
    /// ogni risposta, per i minuti di studio
    pub drill: Vec<Attempt>,
    /// «Aggiungi ai termini»: quando ogni domanda è stata messa a mano nel mazzo (l'ultima volta)
    pub term_marks: HashMap<String, DateTime<Utc>>,
    /// voti del mazzo «Termini da fissare» per domanda: quando e quale (0 non lo so, 1 quasi, 2 lo so)
    pub term_grades: HashMap<String, Vec<(DateTime<Utc>, u8)>>,
}

/// Ultima risposta sbagliata per una lacuna: «Non lo so» o errore segnato «Non lo sapevo».
pub fn last_gap(h: &History, id: &str) -> bool {
    h.last_wrong.contains(id)
        && h.questions.get(id).and_then(|a| a.last()).is_some_and(|x| x.dontknow || x.why.as_deref() == Some("lacuna"))
}

impl Attempt {
    /// Tempo di studio contato per questo tentativo: risposta più lettura della correzione, al
    /// massimo `cap` secondi (una domanda lasciata aperta non vale ore).
    pub fn spent(&self, cap: u32) -> u64 {
        (self.secs + self.read_secs).min(cap) as u64
    }
}

pub fn card_grade_score(grade: u8) -> f64 {
    match grade {
        0 => 0.0,
        1 => 0.4,
        2 => 0.8,
        _ => 1.0,
    }
}

pub fn build_history(sessions: &[Session]) -> History {
    let mut sorted: Vec<&Session> = sessions.iter().collect();
    sorted.sort_by_key(|s| (s.ended_at, s.id.clone()));
    let mut h = History { sessions: sorted.len(), ..Default::default() };
    for s in sorted {
        h.last_activity = Some(h.last_activity.map_or(s.ended_at, |t| t.max(s.ended_at)));
        let old = s.predates_dont_know();
        for it in &s.items {
            if it.term {
                h.term_marks.insert(it.id.clone(), s.ended_at);
            }
            if matches!(s.kind, SessionKind::Drill | SessionKind::Terms) {
                h.drill.push(Attempt { at: s.ended_at, secs: it.secs, read_secs: it.read_secs, ..Default::default() });
                if s.kind == SessionKind::Terms && it.kind == "term" {
                    h.term_grades.entry(it.id.clone()).or_default().push((s.ended_at, it.grade.unwrap_or(0).min(2)));
                }
                continue;
            }
            if s.kind == SessionKind::Flags {
                match it.flag {
                    Some(true) => {
                        h.flagged.insert(it.id.clone());
                    }
                    Some(false) => {
                        h.flagged.remove(&it.id);
                    }
                    None => {}
                }
                continue;
            }
            if it.kind == "card" {
                let g = it.grade.unwrap_or(0);
                let mut sc = card_grade_score(g);
                if it.unsure {
                    sc = sc.min(0.5);
                }
                h.cards.entry(it.id.clone()).or_default().push(Attempt {
                    at: s.ended_at,
                    score: sc,
                    grade: Some(g),
                    unsure: it.unsure,
                    secs: it.secs,
                    ..Default::default()
                });
                if it.unsure {
                    h.flagged.insert(it.id.clone());
                } else if g >= 2 {
                    h.flagged.remove(&it.id);
                }
            } else {
                let correct = it.correct == Some(true) && it.given.is_some();
                let sc = if correct {
                    if it.unsure {
                        0.5
                    } else {
                        1.0
                    }
                } else {
                    0.0
                };
                h.questions.entry(it.id.clone()).or_default().push(Attempt {
                    at: s.ended_at,
                    score: sc,
                    grade: None,
                    unsure: it.unsure,
                    secs: it.secs,
                    read_secs: it.read_secs,
                    dontknow: it.dontknow,
                    why: it.why.clone(),
                    short: old && it.dont_know(true) && !it.dontknow,
                    skipped: it.given.is_none() && !it.dontknow,
                });
                if it.unsure {
                    h.flagged.insert(it.id.clone());
                } else if correct {
                    h.flagged.remove(&it.id);
                }
                if correct {
                    h.last_wrong.remove(&it.id);
                } else {
                    h.last_wrong.insert(it.id.clone());
                }
            }
        }
    }
    h
}

/// L'ultima risposta alla domanda è un «Non lo so» (o, nelle sessioni di prima del pulsante, un
/// completamento sbagliato di uno o due caratteri: vedi [`crate::session::Item::dont_know`]).
pub fn last_dont_know(content: &Content, h: &History, id: &str) -> bool {
    let fill = content.question(id).is_some_and(|q| q.kind == crate::model::QKind::Fill);
    h.questions.get(id).and_then(|a| a.last()).is_some_and(|a| a.dontknow || (fill && a.short))
}

/// forza di un elemento: media pesata delle ultime 3 prove (più recente = più peso)
pub fn strength(attempts: &[Attempt]) -> f64 {
    let mut num = 0.0;
    let mut den = 0.0;
    for (k, a) in attempts.iter().rev().take(3).enumerate() {
        num += RECENCY[k] * a.score;
        den += RECENCY[k];
    }
    if den == 0.0 {
        0.0
    } else {
        num / den
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TopicProgress {
    pub id: String,
    pub name: String,
    /// valore mostrato (0..1)
    pub mastery: f64,
    /// stima automatica pura (senza ancoraggio AI)
    pub auto: f64,
    pub accuracy: f64,
    pub coverage: f64,
    /// presente se la revisione AI ha dato un valore per questo argomento
    pub ai: Option<f64>,
    pub ai_note: String,
    pub questions: u32,
    pub cards: u32,
    pub seen_questions: u32,
    pub seen_cards: u32,
    pub attempts: u32,
    pub flagged: u32,
    pub wrong: u32,
    /// ultima risposta «Non lo so» (a parte dalle sbagliate)
    pub dontknow: u32,
    /// tempo medio per domanda (secondi), sulle risposte cronometrate
    pub avg_secs: f64,
    pub timed: u32,
    /// tempo totale cumulato (domande + flashcard), in secondi
    pub total_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnitProgress {
    pub id: String,
    pub n: u32,
    pub name: String,
    pub cfu: f64,
    pub mastery: f64,
    /// frazione di argomenti con almeno una prova
    pub touched: f64,
    pub questions: u32,
    pub cards: u32,
    pub flagged: u32,
    pub ai_note: String,
    pub avg_secs: f64,
    pub timed: u32,
    pub total_secs: u64,
    pub topics: Vec<TopicProgress>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubjectProgress {
    pub id: String,
    pub name: String,
    pub mastery: f64,
    /// punteggio atteso in simulazione (su 31)
    pub predicted: f64,
    pub flagged: u32,
    pub ai_note: String,
    pub avg_secs: f64,
    pub timed: u32,
    pub total_secs: u64,
    pub units: Vec<UnitProgress>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub overall: f64,
    /// tempo totale di studio cronometrato (secondi)
    pub total_secs: u64,
    pub avg_secs: f64,
    pub subjects: Vec<SubjectProgress>,
    pub anchored_at: Option<DateTime<Utc>>,
}

/// ritmo d'esame: secondi disponibili per domanda (50 min / 31 = ~97 s)
pub fn exam_pace(minutes: u32, questions: usize) -> f64 {
    minutes as f64 * 60.0 / questions.max(1) as f64
}

pub fn predicted_points(mastery: f64, n: usize, correct: f64, wrong_pts: f64) -> f64 {
    // si assume di rispondere a ciò che si sa e a metà di ciò che non si sa
    let n = n as f64;
    (n * mastery * correct + n * (1.0 - mastery) * 0.5 * wrong_pts).clamp(0.0, n * correct)
}

/// Padronanza automatica (accuratezza × copertura, senza la revisione AI) degli argomenti, in una
/// passata sola: la stessa stima di [`compute`] per `auto`, per scelte veloci come il primo giro.
pub fn auto_mastery(content: &Content, h: &History) -> HashMap<String, f64> {
    // per argomento: somma delle forze, peso visto, peso della banca
    let mut acc: HashMap<&str, (f64, f64, f64)> = HashMap::new();
    for q in &content.questions {
        let e = acc.entry(q.topic.as_str()).or_default();
        e.2 += 1.0;
        if let Some(a) = h.questions.get(&q.id) {
            e.0 += strength(a);
            e.1 += 1.0;
        }
    }
    for c in &content.cards {
        let e = acc.entry(c.topic.as_str()).or_default();
        e.2 += CARD_WEIGHT;
        if let Some(a) = h.cards.get(&c.id) {
            e.0 += CARD_WEIGHT * strength(a);
            e.1 += CARD_WEIGHT;
        }
    }
    acc.into_iter()
        .map(|(t, (num, seen, bank))| {
            let accuracy = if seen > 0.0 { num / seen } else { 0.0 };
            let target = COVERAGE_TARGET.min(bank);
            let coverage = if target > 0.0 { (seen / target).min(1.0) } else { 0.0 };
            (t.to_string(), accuracy * coverage)
        })
        .collect()
}

pub fn compute(content: &Content, h: &History, assessment: Option<&Assessment>) -> Progress {
    let syl = content.syllabus();
    let mut q_by_topic: HashMap<&str, Vec<&str>> = HashMap::new();
    for q in &content.questions {
        q_by_topic.entry(q.topic.as_str()).or_default().push(q.id.as_str());
    }
    let mut c_by_topic: HashMap<&str, Vec<&str>> = HashMap::new();
    for c in &content.cards {
        c_by_topic.entry(c.topic.as_str()).or_default().push(c.id.as_str());
    }
    let anchor_time = assessment.map(|a| a.generated_at);

    let mut subjects = Vec::new();
    for sub in &syl.subjects {
        let mut units = Vec::new();
        let mut sub_flagged = 0;
        for unit in &sub.units {
            let mut topics = Vec::new();
            for t in &unit.topics {
                let qs = q_by_topic.get(t.id.as_str()).cloned().unwrap_or_default();
                let cs = c_by_topic.get(t.id.as_str()).cloned().unwrap_or_default();
                let mut num = 0.0;
                let mut seen_w = 0.0;
                let mut seen_q = 0;
                let mut seen_c = 0;
                let mut attempts = 0;
                let mut flagged = 0;
                let mut wrong = 0;
                let mut dontknow = 0;
                let mut t_sum = 0u64;
                let mut t_n = 0u32;
                let mut total = 0u64;
                // evidenza successiva all'ancoraggio
                let mut new_num = 0.0;
                let mut new_w = 0.0;
                for id in &qs {
                    if h.flagged.contains(*id) {
                        flagged += 1;
                    }
                    if h.last_wrong.contains(*id) {
                        if last_dont_know(content, h, id) {
                            dontknow += 1;
                        } else {
                            wrong += 1;
                        }
                    }
                    if let Some(a) = h.questions.get(*id) {
                        for x in a.iter().filter(|x| x.secs > 0 && x.secs < 1800) {
                            t_sum += x.secs as u64;
                            t_n += 1;
                        }
                        total += a.iter().map(|x| x.spent(1800)).sum::<u64>();
                        seen_q += 1;
                        attempts += a.len() as u32;
                        num += strength(a);
                        seen_w += 1.0;
                        if let Some(at) = anchor_time {
                            for x in a.iter().filter(|x| x.at > at) {
                                new_num += x.score;
                                new_w += 1.0;
                            }
                        }
                    }
                }
                for id in &cs {
                    if h.flagged.contains(*id) {
                        flagged += 1;
                    }
                    if let Some(a) = h.cards.get(*id) {
                        total += a.iter().map(|x| x.spent(600)).sum::<u64>();
                        seen_c += 1;
                        attempts += a.len() as u32;
                        num += CARD_WEIGHT * strength(a);
                        seen_w += CARD_WEIGHT;
                        if let Some(at) = anchor_time {
                            for x in a.iter().filter(|x| x.at > at) {
                                new_num += CARD_WEIGHT * x.score;
                                new_w += CARD_WEIGHT;
                            }
                        }
                    }
                }
                let bank = qs.len() as f64 + CARD_WEIGHT * cs.len() as f64;
                let accuracy = if seen_w > 0.0 { num / seen_w } else { 0.0 };
                let target = COVERAGE_TARGET.min(bank);
                let coverage = if target > 0.0 { (seen_w / target).min(1.0) } else { 0.0 };
                let auto = accuracy * coverage;
                let ta = assessment.and_then(|a| a.topics.get(&t.id));
                let mastery = match ta {
                    Some(ta) => (ANCHOR_WEIGHT * ta.mastery.clamp(0.0, 1.0) + new_num) / (ANCHOR_WEIGHT + new_w),
                    None => auto,
                };
                sub_flagged += flagged;
                topics.push(TopicProgress {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    mastery,
                    auto,
                    accuracy,
                    coverage,
                    ai: ta.map(|x| x.mastery),
                    ai_note: ta.map(|x| x.note.clone()).unwrap_or_default(),
                    questions: qs.len() as u32,
                    cards: cs.len() as u32,
                    seen_questions: seen_q,
                    seen_cards: seen_c,
                    attempts,
                    flagged,
                    wrong,
                    dontknow,
                    avg_secs: if t_n > 0 { t_sum as f64 / t_n as f64 } else { 0.0 },
                    timed: t_n,
                    total_secs: total,
                });
            }
            let n = topics.len().max(1) as f64;
            let mastery = topics.iter().map(|t| t.mastery).sum::<f64>() / n;
            let u_timed: u32 = topics.iter().map(|t| t.timed).sum();
            let u_avg = if u_timed > 0 {
                topics.iter().map(|t| t.avg_secs * t.timed as f64).sum::<f64>() / u_timed as f64
            } else {
                0.0
            };
            let touched = topics.iter().filter(|t| t.attempts > 0 || t.ai.is_some()).count() as f64 / n;
            units.push(UnitProgress {
                id: unit.id.clone(),
                n: unit.n,
                name: unit.name.clone(),
                cfu: unit.cfu,
                mastery,
                touched,
                questions: topics.iter().map(|t| t.questions).sum(),
                cards: topics.iter().map(|t| t.cards).sum(),
                flagged: topics.iter().map(|t| t.flagged).sum(),
                ai_note: assessment.and_then(|a| a.units.get(&unit.id)).map(|n| n.note.clone()).unwrap_or_default(),
                avg_secs: u_avg,
                timed: u_timed,
                total_secs: topics.iter().map(|t| t.total_secs).sum(),
                topics,
            });
        }
        let cfu: f64 = units.iter().map(|u| u.cfu).sum();
        // senza CFU nel pacchetto le unità pesano uguale
        let mastery = if cfu > 0.0 {
            units.iter().map(|u| u.cfu * u.mastery).sum::<f64>() / cfu
        } else if units.is_empty() {
            0.0
        } else {
            units.iter().map(|u| u.mastery).sum::<f64>() / units.len() as f64
        };
        let s_timed: u32 = units.iter().map(|u| u.timed).sum();
        let s_avg = if s_timed > 0 {
            units.iter().map(|u| u.avg_secs * u.timed as f64).sum::<f64>() / s_timed as f64
        } else {
            0.0
        };
        subjects.push(SubjectProgress {
            id: sub.id.clone(),
            name: sub.name.clone(),
            mastery,
            predicted: predicted_points(mastery, syl.exam.questions, syl.exam.right(), syl.exam.wrong),
            flagged: sub_flagged,
            ai_note: assessment.and_then(|a| a.subjects.get(&sub.id)).map(|n| n.note.clone()).unwrap_or_default(),
            avg_secs: s_avg,
            timed: s_timed,
            total_secs: units.iter().map(|u| u.total_secs).sum(),
            units,
        });
    }
    let overall =
        if subjects.is_empty() { 0.0 } else { subjects.iter().map(|s| s.mastery).sum::<f64>() / subjects.len() as f64 };
    let timed: u32 = subjects.iter().map(|s| s.timed).sum();
    let avg_secs =
        if timed > 0 { subjects.iter().map(|s| s.avg_secs * s.timed as f64).sum::<f64>() / timed as f64 } else { 0.0 };
    let total_secs = subjects.iter().map(|s| s.total_secs).sum();
    Progress { overall, total_secs, avg_secs, subjects, anchored_at: anchor_time }
}

/// Controlli di `prep validate` su `progress/assessment.json`, che scrive un'AI: formato, id che
/// esistono nel pacchetto, padronanza tra 0 e 1 e data non nel futuro. L'app scarterebbe in
/// silenzio un file illeggibile e ignorerebbe gli id sconosciuti; con `generated_at` nel futuro
/// nessuna sessione verrebbe dopo l'ancoraggio.
pub fn check_assessment(txt: &str, content: &Content, now: DateTime<Utc>) -> Vec<String> {
    const F: &str = "progress/assessment.json";
    let a: Assessment = match serde_json::from_str(txt) {
        Ok(a) => a,
        Err(e) => return vec![format!("{F}: formato non valido ({e})")],
    };
    let mut w = Vec::new();
    if a.generated_at > now + chrono::Duration::minutes(10) {
        w.push(format!("{F}: generated_at nel futuro ({})", a.generated_at.to_rfc3339()));
    }
    for id in a.subjects.keys().filter(|id| content.subject(id).is_none()) {
        w.push(format!("{F}: materia sconosciuta '{id}'"));
    }
    for id in a.units.keys().filter(|id| content.unit(id).is_none()) {
        w.push(format!("{F}: unità sconosciuta '{id}'"));
    }
    for (id, t) in &a.topics {
        if content.topic(id).is_none() {
            w.push(format!("{F}: argomento sconosciuto '{id}'"));
        }
        if !(0.0..=1.0).contains(&t.mastery) {
            w.push(format!("{F}: {id}: mastery {} fuori da 0..1", t.mastery));
        }
    }
    for p in a.priorities.iter().filter(|p| content.topic(&p.topic).is_none()) {
        w.push(format!("{F}: priorità su un argomento sconosciuto '{}'", p.topic));
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Item, Session, SessionKind};
    use chrono::TimeZone;

    fn content() -> Content {
        let syl = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/esempio/content/syllabus.json"
        ))
        .unwrap();
        let q = r#"{"schema":1,"questions":[
          {"id":"a","topic":"mat-u1-t1","type":"mcq","text":"?","options":["x","y"],"answer":0},
          {"id":"b","topic":"mat-u1-t1","type":"mcq","text":"?","options":["x","y"],"answer":0}]}"#;
        Content::from_files([("content/syllabus.json", syl.as_str()), ("content/questions/t.json", q)])
    }

    fn session(at: i64, items: Vec<(&str, bool, bool)>) -> Session {
        let t = Utc.timestamp_opt(1_790_000_000 + at, 0).unwrap();
        Session {
            schema: 1,
            id: format!("s{at}"),
            kind: SessionKind::Practice,
            subject: None,
            unit: None,
            started_at: t,
            ended_at: t,
            app_version: String::new(),
            device: String::new(),
            items: items
                .into_iter()
                .map(|(id, ok, unsure)| Item {
                    id: id.into(),
                    topic: "mat-u1-t1".into(),
                    kind: "q".into(),
                    given: Some("A".into()),
                    correct: Some(ok),
                    unsure,
                    grade: None,
                    flag: None,
                    secs: 0,
                    note: None,
                    dontknow: false,
                    typo: false,
                    term: false,
                    skip_read: false,
                    read_secs: 0,
                    why: None,
                    contested: false,
                })
                .collect(),
            score: None,
            weights: Default::default(),
            scores: Default::default(),
            minutes: None,
        }
    }

    fn topic(p: &Progress) -> &TopicProgress {
        &p.subjects[0].units[0].topics[0]
    }

    #[test]
    fn dont_know_is_an_error_for_review_but_counted_apart() {
        // vecchia sessione senza il campo: si legge come prima
        let old: Item =
            serde_json::from_str(r#"{"id":"a","topic":"t","kind":"q","given":"B","correct":false,"secs":9}"#).unwrap();
        assert!(!old.dontknow && !old.dont_know(false));
        // «Non lo so»: niente risposta, omessa nel punteggio, salvata con dontknow
        let mut s = session(0, vec![("a", false, false), ("b", false, false)]);
        s.items[0].given = None;
        s.items[0].dontknow = true;
        let j = serde_json::to_string(&s.items[0]).unwrap();
        assert!(j.contains(r#""dontknow":true"#) && !j.contains("given"), "{j}");
        assert!(!serde_json::to_string(&s.items[1]).unwrap().contains("dontknow"));
        let sc = crate::session::score_items(&s.items, 1.0, -0.1, 0.0);
        assert_eq!((sc.omitted, sc.wrong), (1, 1));
        // per la ripetizione è un errore: torna nel ripasso
        let c = content();
        let h = build_history(&[s]);
        assert!(h.last_wrong.contains("a"));
        let r = crate::select::review(&c, &h, &crate::select::Scope::Topic("mat-u1-t1".into()), 10);
        assert!(r.contains(&"a".to_string()));
        // nel report: una non saputa e una sbagliata
        let p = compute(&c, &h, None);
        assert_eq!((topic(&p).dontknow, topic(&p).wrong), (1, 1));
        assert!(last_dont_know(&c, &h, "a") && !last_dont_know(&c, &h, "b"));
        // poi giusta: non è più tra le non sapute
        let h = build_history(&[session(0, vec![("a", false, false)]), session(10, vec![("a", true, false)])]);
        assert!(!last_dont_know(&c, &h, "a"));
    }

    #[test]
    fn full_simulation_scores_and_passes_each_subject_apart() {
        let c = content();
        let mut rules = c.syllabus().exam.clone();
        (rules.correct, rules.wrong, rules.omitted, rules.pass) = (1.0, -0.1, 0.0, 3.0);
        let it = |id: &str, topic: &str, given: Option<&str>, ok: bool| Item {
            id: id.into(),
            topic: topic.into(),
            kind: "q".into(),
            given: given.map(str::to_string),
            correct: Some(ok),
            unsure: false,
            grade: None,
            flag: None,
            secs: 60,
            note: None,
            dontknow: false,
            typo: false,
            term: false,
            skip_read: false,
            read_secs: 0,
            why: None,
            contested: false,
        };
        // prima materia 4 giuste (4 punti, sopra la soglia di 3); seconda 1 giusta, 2 sbagliate e
        // 1 omessa (0,8). Il totale (4,8) supererebbe la soglia: non conta, le materie sono a parte
        let mut s = session(0, vec![]);
        s.kind = SessionKind::Exam;
        for k in 0..4 {
            s.items.push(it(&format!("m{k}"), "mat-u1-t1", Some("A"), true));
        }
        s.items.push(it("s0", "sci-u1-t1", Some("A"), true));
        s.items.push(it("s1", "sci-u1-t1", Some("B"), false));
        s.items.push(it("s2", "sci-u1-t2", Some("B"), false));
        s.items.push(it("s3", "sci-u1-t2", None, false));
        // come le prove salvate prima: solo il totale, segnato superato
        let mut tot = crate::session::score_items(&s.items, 1.0, -0.1, 0.0);
        tot.passed = Some(tot.points >= rules.pass);
        s.score = Some(tot);
        let v = s.by_subject(&c, &rules);
        assert_eq!(v.iter().map(|x| x.subject.as_str()).collect::<Vec<_>>(), ["mat", "sci"]);
        assert_eq!((v[0].score.points, v[0].score.passed, v[0].secs), (4.0, Some(true), 240));
        assert!((v[1].score.points - 0.8).abs() < 1e-9);
        assert_eq!((v[1].score.max, v[1].score.passed, v[1].score.omitted), (4.0, Some(false), 1));
        assert_eq!(s.exam_passed(&c, &rules), Some(false));
        // nel file nuovo: punteggio di ogni materia e superata solo se passano tutte
        s.rescore(&c, &rules, false);
        assert_eq!(s.scores.len(), 2);
        assert_eq!(s.score.as_ref().unwrap().passed, Some(false));
        let j = s.to_json();
        assert!(j.contains("\"scores\""), "{j}");
        assert!(s.commit_message(None).contains("mat 4.0/4") && s.commit_message(None).contains("non superata"));
        // una materia sola: niente righe per materia, soglia sul suo punteggio
        s.items.retain(|i| i.topic.starts_with("mat"));
        s.rescore(&c, &rules, false);
        assert!(s.scores.is_empty() && !s.to_json().contains("\"scores\""));
        assert_eq!(s.exam_passed(&c, &rules), Some(true));
        // fuori dalle simulazioni non c'è niente per materia
        s.kind = SessionKind::Practice;
        assert!(s.by_subject(&c, &rules).is_empty());
    }

    #[test]
    fn drill_counts_only_as_study_time() {
        let c = content();
        // sbagliate in allenamento, poi rifatte giuste subito nella ripetizione
        let first = session(0, vec![("a", false, false), ("b", false, true)]);
        let mut drill = session(60, vec![("a", true, false), ("b", true, false)]);
        drill.kind = SessionKind::Drill;
        for it in &mut drill.items {
            it.secs = 40;
            it.read_secs = 20;
        }
        let only = build_history(std::slice::from_ref(&first));
        let both = build_history(&[first.clone(), drill.clone()]);
        // padronanza, ripasso e insicure come senza la ripetizione
        assert_eq!(both.questions.len(), only.questions.len());
        assert_eq!(both.questions["a"].len(), 1);
        assert_eq!(both.last_wrong, only.last_wrong);
        assert_eq!(both.flagged, only.flagged);
        let (p0, p1) = (compute(&c, &only, None), compute(&c, &both, None));
        assert_eq!(p0.overall, p1.overall);
        // il tempo sì: due risposte da un minuto
        let day = drill.ended_at.with_timezone(&chrono::Local).date_naive();
        assert_eq!(crate::plan::minutes_on(&both, 0, day) - crate::plan::minutes_on(&only, 0, day), 2);
        // il file si scrive e si rilegge come «drill»
        let j = drill.to_json();
        assert!(j.contains("\"kind\": \"drill\""), "{j}");
        let back: Session = serde_json::from_str(&j).unwrap();
        assert_eq!(back.kind, SessionKind::Drill);
        drill.rescore(&c, &c.syllabus().exam, false);
        assert!(drill.commit_message(None).starts_with("ripetizione"), "{}", drill.commit_message(None));
    }

    #[test]
    fn short_wrong_fill_counts_as_dont_know() {
        let it = |given: &str, ok: bool| Item {
            id: "f".into(),
            topic: "t".into(),
            kind: "q".into(),
            given: Some(given.into()),
            correct: Some(ok),
            unsure: false,
            grade: None,
            flag: None,
            secs: 3,
            note: None,
            dontknow: false,
            typo: false,
            term: false,
            skip_read: false,
            read_secs: 0,
            why: None,
            contested: false,
        };
        // completamento «a» sbagliato: scritto solo per vedere la spiegazione
        assert!(it("a", false).dont_know(true));
        assert!(it(" x ", false).dont_know(true));
        // risposta vera sbagliata, o giusta, o crocetta: no
        assert!(!it("cloro", false).dont_know(true));
        assert!(!it("Na", true).dont_know(true));
        assert!(!it("B", false).dont_know(false));
        // solo nelle sessioni di allenamento di prima del pulsante
        let mut old = session(0, vec![("f", false, false)]);
        old.items[0] = it("a", false);
        assert!(old.predates_dont_know());
        assert!(build_history(std::slice::from_ref(&old)).questions["f"][0].short);
        let mut new = old.clone();
        new.started_at = Utc.timestamp_opt(1_800_000_000, 0).unwrap(); // gennaio 2027
        assert!(!new.predates_dont_know());
        assert!(!build_history(&[new]).questions["f"][0].short);
        let mut exam = old.clone();
        exam.kind = SessionKind::Exam;
        assert!(!exam.predates_dont_know());
    }

    #[test]
    fn unsure_counts_half_and_flags() {
        let c = content();
        let h = build_history(&[session(0, vec![("a", true, true), ("b", true, false)])]);
        assert!(h.flagged.contains("a"));
        let p = compute(&c, &h, None);
        // accuratezza (0.5+1)/2, copertura 2/2
        assert!((topic(&p).mastery - 0.75).abs() < 1e-9);
        // risposta sicura e corretta toglie la segnalazione
        let h = build_history(&[session(0, vec![("a", true, true)]), session(10, vec![("a", true, false)])]);
        assert!(!h.flagged.contains("a"));
    }

    #[test]
    fn ai_anchor_then_updates() {
        let c = content();
        let s0 = session(0, vec![("a", false, false)]);
        let a = Assessment {
            schema: 1,
            generated_at: Utc.timestamp_opt(1_790_000_005, 0).unwrap(),
            generated_by: String::new(),
            summary: String::new(),
            subjects: Default::default(),
            units: Default::default(),
            topics: [("mat-u1-t1".to_string(), TopicAssessment { mastery: 0.6, note: String::new() })].into(),
            priorities: vec![],
            plan: vec![],
        };
        let p = compute(&c, &build_history(std::slice::from_ref(&s0)), Some(&a));
        assert!((topic(&p).mastery - 0.6).abs() < 1e-9);
        let p = compute(&c, &build_history(&[s0, session(10, vec![("a", true, false)])]), Some(&a));
        assert!((topic(&p).mastery - (4.0 * 0.6 + 1.0) / 5.0).abs() < 1e-9);
    }

    #[test]
    fn revisione_ai_controllata() {
        let c = content();
        let now = Utc.timestamp_opt(1_790_000_000, 0).unwrap();
        let ok = r#"{"schema":1,"generated_at":"2026-09-20T10:00:00Z","subjects":{"mat":{"note":"x"}},
            "units":{"mat-u1":{"note":"y"}},"topics":{"mat-u1-t1":{"mastery":0.4}},
            "priorities":[{"topic":"mat-u1-t1","reason":"z"}]}"#;
        assert!(check_assessment(ok, &c, now).is_empty(), "{:?}", check_assessment(ok, &c, now));
        let bad = r#"{"schema":1,"generated_at":"2030-01-01T00:00:00Z","subjects":{"zzz":{}},
            "units":{"mat-u9":{}},"topics":{"mat-u1-t1":{"mastery":1.5},"nope":{"mastery":0.2}},
            "priorities":[{"topic":"boh"}]}"#;
        let w = check_assessment(bad, &c, now);
        for want in ["nel futuro", "'zzz'", "'mat-u9'", "fuori da 0..1", "'nope'", "'boh'"] {
            assert!(w.iter().any(|x| x.contains(want)), "manca {want}: {w:?}");
        }
        assert_eq!(w.len(), 6);
        assert!(check_assessment("{", &c, now)[0].contains("formato non valido"));
        // senza generated_at non si legge (l'app lo scarterebbe)
        assert!(!check_assessment(r#"{"schema":1}"#, &c, now).is_empty());
    }

    #[test]
    fn predicted_points_uses_correct_weight() {
        let p_hi = predicted_points(0.9, 60, 1.5, -0.4);
        assert!((p_hi - 79.8).abs() < 1e-6, "got {p_hi}");
        let p_lo = predicted_points(0.4, 60, 0.5, 0.0);
        assert!((p_lo - 12.0).abs() < 1e-6, "got {p_lo}");
        assert!(predicted_points(1.2, 60, 0.5, 0.0) <= 30.0);
    }
}
