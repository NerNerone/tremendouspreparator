//! Obiettivi del giorno: quali argomenti studiare oggi e con che ritmo, dati i progressi e i
//! giorni che mancano all'appello. L'utente conferma (o modifica) la proposta; gli obiettivi
//! confermati sono salvati in `goals.json` e il loro avanzamento si calcola dallo storico.
//!
//! Sincronizzazione tra dispositivi: ogni modifica degli obiettivi crea anche un file nuovo in
//! `progress/goals/<giorno>/` (i commit dell'app creano solo file, mai li sovrascrivono); ogni
//! dispositivo usa la versione con `updated_at` più recente tra la sua e quelle scaricate.
//! Cancellare gli obiettivi registra una versione con `topics` vuoto.

use crate::content::Content;
use crate::progress::{exam_pace, History, Progress};
use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const GOALS_FILE: &str = "goals.json";
/// Cartella del repository con le versioni degli obiettivi.
pub const GOALS_DIR: &str = "progress/goals";
/// Tentativi per argomento che vorremmo aver fatto prima dell'esame.
const TARGET_ATTEMPTS: u32 = 15;
/// Giorni finali lasciati alle sole simulazioni.
const SIM_DAYS: i64 = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub topic: String,
    pub name: String,
    pub subject: String,
    pub unit: String,
    pub score: f64,
    pub reasons: Vec<String>,
    /// domande consigliate oggi su questo argomento
    pub target: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayPlan {
    pub days_left: i64,
    pub questions: u32,
    pub minutes: u32,
    pub cards_due: usize,
    pub note: String,
    pub suggestions: Vec<Suggestion>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Goals {
    /// "AAAA-MM-GG", giorno locale
    pub date: String,
    pub topics: Vec<String>,
    pub targets: Vec<u32>,
    #[serde(default)]
    pub confirmed_at: Option<DateTime<chrono::Utc>>,
    /// ultima modifica (per scegliere la versione più recente tra i dispositivi)
    #[serde(default)]
    pub updated_at: Option<DateTime<chrono::Utc>>,
    /// obiettivi presi dal piano: `updated_at` della versione del piano; assente se scelti o
    /// cambiati a mano
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_plan: Option<DateTime<chrono::Utc>>,
}

/// Obiettivi di oggi rispetto al piano in vigore (vedi [`plan_sync`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanSync {
    /// allineati, o il piano non dice niente per oggi
    Keep,
    /// presi da un piano più vecchio (o assenti): si rifanno dal piano in vigore
    Regenerate,
    /// scelti o cambiati a mano e diversi dal piano: restano, con l'avviso «Riallinea al piano»
    Diverged,
}

/// Cosa fare degli obiettivi di `day` (`goals`, anche cancellati) con il piano `s`. Quelli presi
/// dal piano seguono il piano più recente; quelli scelti a mano non si toccano mai da soli.
pub fn plan_sync(goals: Option<&Goals>, s: &crate::schedule::Schedule, content: &Content, day: NaiveDate) -> PlanSync {
    let Some(planned) = Goals::from_plan(s, content, day) else {
        return PlanSync::Keep;
    };
    let Some(g) = goals else {
        return PlanSync::Regenerate;
    };
    match g.from_plan {
        Some(at) if at == s.updated_at => PlanSync::Keep,
        Some(_) => PlanSync::Regenerate,
        None => {
            let set = |v: &[String]| v.iter().cloned().collect::<std::collections::BTreeSet<_>>();
            if set(&g.topics) == set(&planned.topics) {
                PlanSync::Keep
            } else {
                PlanSync::Diverged
            }
        }
    }
}

impl Goals {
    pub fn load(dir: &Path) -> Option<Goals> {
        serde_json::from_str(&crate::vfs::read_to_string(&dir.join(GOALS_FILE)).ok()?).ok()
    }
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        crate::vfs::write(&dir.join(GOALS_FILE), serde_json::to_string_pretty(self)?.as_bytes())
    }
    pub fn is_for(&self, day: NaiveDate) -> bool {
        self.date == day.format("%Y-%m-%d").to_string()
    }

    fn stamp(&self) -> Option<DateTime<chrono::Utc>> {
        self.updated_at.or(self.confirmed_at)
    }

    /// Versione più recente per `day` tra quella locale e quelle sincronizzate. Può avere
    /// `topics` vuoto: obiettivi cancellati.
    pub fn latest(store: &crate::store::Store, day: NaiveDate) -> Option<Goals> {
        let mut best = Goals::load(&store.root).filter(|g| g.is_for(day));
        let dir = store.mirror_path(&format!("{GOALS_DIR}/{}", day.format("%Y-%m-%d")))?;
        for p in crate::vfs::list_dir(&dir) {
            let Ok(t) = crate::vfs::read_to_string(&p) else {
                continue;
            };
            let Ok(g) = serde_json::from_str::<Goals>(&t) else {
                continue;
            };
            if g.is_for(day) && best.as_ref().is_none_or(|b| g.stamp() > b.stamp()) {
                best = Some(g);
            }
        }
        best
    }

    /// Obiettivi di `day` presi dal piano: gli argomenti del giorno che il pacchetto conosce,
    /// almeno 5 domande l'uno. None se il piano non ne ha.
    pub fn from_plan(s: &crate::schedule::Schedule, content: &Content, day: NaiveDate) -> Option<Goals> {
        let items: Vec<_> = s.day(day)?.topics.iter().filter(|i| content.topic(&i.topic).is_some()).collect();
        if items.is_empty() {
            return None;
        }
        Some(Goals {
            date: day.format("%Y-%m-%d").to_string(),
            topics: items.iter().map(|i| i.topic.clone()).collect(),
            targets: items.iter().map(|i| i.questions.max(5)).collect(),
            confirmed_at: Some(chrono::Utc::now()),
            updated_at: None,
            from_plan: Some(s.updated_at),
        })
    }

    /// Salva obiettivi scelti o cambiati a mano (non più legati al piano): in locale e in coda
    /// per gli altri dispositivi.
    pub fn record(&mut self, store: &crate::store::Store) -> std::io::Result<()> {
        self.from_plan = None;
        self.write(store)
    }

    /// Salva obiettivi presi dal piano (vedi [`Goals::from_plan`]): una versione nuova, le
    /// vecchie restano.
    pub fn record_from_plan(&mut self, store: &crate::store::Store) -> std::io::Result<()> {
        self.write(store)
    }

    fn write(&mut self, store: &crate::store::Store) -> std::io::Result<()> {
        self.write_at(store, chrono::Utc::now())
    }

    fn write_at(&mut self, store: &crate::store::Store, mut now: chrono::DateTime<chrono::Utc>) -> std::io::Result<()> {
        let path_at = |t: chrono::DateTime<chrono::Utc>| {
            format!("{GOALS_DIR}/{}/{}.json", self.date, t.format("%Y%m%dT%H%M%S%3fZ"))
        };
        // due versioni nello stesso millesimo non si sovrascrivono: ogni versione resta
        while store.mirror_path(&path_at(now)).is_some_and(|p| crate::vfs::exists(&p)) {
            now += chrono::Duration::milliseconds(1);
        }
        self.updated_at = Some(now);
        self.save(&store.root)?;
        let id = format!("goals-{}", now.format("%Y%m%dT%H%M%S%3fZ"));
        let path = path_at(now);
        let msg = if self.topics.is_empty() {
            format!("obiettivi {}: cancellati", self.date)
        } else {
            format!("obiettivi {}: {} argomenti", self.date, self.topics.len())
        };
        store.record_file(&id, path, serde_json::to_string_pretty(self)?.into_bytes(), &msg)
    }

    /// Obiettivi cancellati per il giorno `date`.
    pub fn cleared(date: &str) -> Goals {
        Goals { date: date.to_string(), ..Default::default() }
    }
}

/// Domande a cui hai risposto `day` (ora locale), per argomento.
pub fn done_on(content: &Content, h: &History, day: NaiveDate) -> HashMap<String, u32> {
    let mut out: HashMap<String, u32> = HashMap::new();
    for (qid, atts) in &h.questions {
        let Some(q) = content.question(qid) else {
            continue;
        };
        let n = atts.iter().filter(|a| a.at.with_timezone(&Local).date_naive() == day).count() as u32;
        if n > 0 {
            *out.entry(q.topic.clone()).or_default() += n;
        }
    }
    out
}

/// Minuti di studio di `day` (ora locale): domande e flashcard (risposta più lettura della
/// correzione, al massimo 10 minuti l'una, come [`crate::schedule::usual_minutes`]) più
/// `reading_secs`, il tempo nel lettore dei libri di quel giorno.
pub fn minutes_on(h: &History, reading_secs: u32, day: NaiveDate) -> u32 {
    let secs: u64 = h
        .questions
        .values()
        .chain(h.cards.values())
        .flatten()
        .chain(&h.drill)
        .filter(|a| a.at.with_timezone(&Local).date_naive() == day)
        .map(|a| a.spent(600))
        .sum();
    ((secs + reading_secs as u64) / 60) as u32
}

fn last_seen(content: &Content, h: &History) -> HashMap<String, NaiveDate> {
    last_seen_before(content, h, NaiveDate::MAX)
}

/// Ultimo giorno (ora locale) con una domanda sull'argomento, contando solo i giorni prima di
/// `before`.
fn last_seen_before(content: &Content, h: &History, before: NaiveDate) -> HashMap<String, NaiveDate> {
    let mut out: HashMap<String, NaiveDate> = HashMap::new();
    for (qid, atts) in &h.questions {
        let Some(q) = content.question(qid) else {
            continue;
        };
        if let Some(d) = atts.iter().map(|a| a.at.with_timezone(&Local).date_naive()).filter(|d| *d < before).max() {
            let e = out.entry(q.topic.clone()).or_insert(d);
            if d > *e {
                *e = d;
            }
        }
    }
    out
}

/// Argomento da ripassare: già studiato ma non più toccato da qualche giorno.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewDue {
    pub topic: String,
    pub name: String,
    pub subject: String,
    /// giorni dall'ultima domanda sull'argomento
    pub days: i64,
    pub mastery: f64,
    /// domande consigliate per il ripasso
    pub target: u32,
}

/// Ripasso distanziato: argomenti su cui hai già lavorato ma che non tocchi da almeno
/// `min_days` giorni. Prima quelli fermi da più tempo e meno padroneggiati.
pub fn review_due(
    content: &Content,
    progress: &Progress,
    h: &History,
    today: NaiveDate,
    min_days: i64,
    max: usize,
) -> Vec<ReviewDue> {
    review_from(progress, &last_seen(content, h), today, min_days, max)
}

/// Il ripasso di oggi come era all'inizio della giornata: le domande di oggi non tolgono un
/// argomento dalla lista (così in Home resta, segnato fatto, e il contatore non torna indietro).
pub fn review_of_day(
    content: &Content,
    progress: &Progress,
    h: &History,
    today: NaiveDate,
    min_days: i64,
    max: usize,
) -> Vec<ReviewDue> {
    review_from(progress, &last_seen_before(content, h, today), today, min_days, max)
}

fn review_from(
    progress: &Progress,
    seen: &HashMap<String, NaiveDate>,
    today: NaiveDate,
    min_days: i64,
    max: usize,
) -> Vec<ReviewDue> {
    let mut out: Vec<(f64, ReviewDue)> = Vec::new();
    for s in &progress.subjects {
        for u in &s.units {
            for t in &u.topics {
                let Some(&last) = seen.get(&t.id) else {
                    continue;
                };
                let days = (today - last).num_days();
                if days < min_days {
                    continue;
                }
                // la memoria decade col tempo: più giorni e meno padronanza = più urgente
                let urgency = days.min(30) as f64 * (1.2 - t.mastery.clamp(0.0, 1.0));
                let target = if t.mastery < 0.5 { 10 } else { 6 };
                out.push((
                    urgency,
                    ReviewDue {
                        topic: t.id.clone(),
                        name: t.name.clone(),
                        subject: s.name.clone(),
                        days,
                        mastery: t.mastery,
                        target,
                    },
                ));
            }
        }
    }
    out.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    out.into_iter().take(max).map(|(_, r)| r).collect()
}

fn mmss(secs: f64) -> String {
    let s = secs.round() as u64;
    if s >= 60 {
        format!("{}:{:02}", s / 60, s % 60)
    } else {
        format!("{s} s")
    }
}

/// Un argomento che il piano può proporre: punteggio e motivi (come nel piano del giorno),
/// domande che servono ancora, secondi a domanda e materia.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub s: Suggestion,
    pub need: u32,
    pub secs: f64,
    pub subject_id: String,
    pub mastery: f64,
}

/// Gli argomenti con domande, dal più urgente: padronanza, crediti, mai affrontati, lenti,
/// da rivedere, fermi da giorni (visti ieri o oggi pesano meno).
pub fn candidates(content: &Content, progress: &Progress, h: &History, today: NaiveDate) -> Vec<Candidate> {
    let rules = &content.syllabus().exam;
    let pace = exam_pace(rules.minutes, rules.questions);
    let seen = last_seen(content, h);
    let max_cfu = progress.subjects.iter().flat_map(|s| s.units.iter().map(|u| u.cfu)).fold(1.0_f64, f64::max);
    let mut cands: Vec<Candidate> = Vec::new();
    for s in &progress.subjects {
        for u in &s.units {
            for t in &u.topics {
                if t.questions == 0 {
                    continue;
                }
                let mut need = TARGET_ATTEMPTS.saturating_sub(t.attempts);
                if t.mastery < 0.6 {
                    need += 5;
                }
                let mut score = (1.0 - t.mastery) + 0.3 * u.cfu / max_cfu;
                let mut reasons = Vec::new();
                if t.seen_questions == 0 {
                    score += 0.4;
                    reasons.push("mai affrontato".to_string());
                } else {
                    reasons.push(format!("padronanza {:.0}%", t.mastery * 100.0));
                }
                if t.timed >= 3 && t.avg_secs > pace * 1.3 {
                    score += 0.25;
                    reasons.push(format!("lento: {}/domanda", mmss(t.avg_secs)));
                }
                let trouble = (t.flagged + t.wrong).min(5);
                if trouble > 0 {
                    score += 0.05 * trouble as f64;
                    reasons.push(format!("{trouble} da rivedere"));
                }
                match seen.get(&t.id).map(|d| (today - *d).num_days()) {
                    Some(d) if d <= 1 => score -= 0.3,
                    Some(d) if d >= 7 => {
                        score += 0.15;
                        reasons.push(format!("non lo vedi da {d} giorni"));
                    }
                    _ => {}
                }
                cands.push(Candidate {
                    s: Suggestion {
                        topic: t.id.clone(),
                        name: t.name.clone(),
                        subject: s.name.clone(),
                        unit: format!("U{} {}", u.n, u.name),
                        score,
                        reasons,
                        target: 0,
                    },
                    need,
                    secs: if t.timed >= 3 && t.avg_secs > 0.0 { t.avg_secs } else { pace },
                    subject_id: s.id.clone(),
                    mastery: t.mastery,
                });
            }
        }
    }
    cands.sort_by(|a, b| b.s.score.partial_cmp(&a.s.score).unwrap_or(std::cmp::Ordering::Equal));
    cands
}

/// Proposta per `today`. `n` = numero di argomenti da suggerire.
pub fn suggest(
    content: &Content,
    progress: &Progress,
    h: &History,
    today: NaiveDate,
    exam: Option<(&str, NaiveDate)>,
    cards_due: usize,
    n: usize,
) -> DayPlan {
    let rules = &content.syllabus().exam;
    let pace = exam_pace(rules.minutes, rules.questions);
    let all = candidates(content, progress, h, today);
    let needed: u32 = all.iter().map(|c| c.need).sum();
    let cands: Vec<Suggestion> = all.into_iter().map(|c| c.s).collect();

    // varietà: al più 2 argomenti per materia, finché è possibile
    let mut picked: Vec<Suggestion> = Vec::new();
    let mut per_subject: HashMap<String, usize> = HashMap::new();
    for c in &cands {
        if picked.len() >= n {
            break;
        }
        let k = per_subject.entry(c.subject.clone()).or_default();
        if *k < 2 {
            *k += 1;
            picked.push(c.clone());
        }
    }
    for c in &cands {
        if picked.len() >= n {
            break;
        }
        if !picked.iter().any(|p| p.topic == c.topic) {
            picked.push(c.clone());
        }
    }

    let days_left = exam.map(|(_, d)| (d - today).num_days()).unwrap_or(60);
    let study_days = (days_left - SIM_DAYS).max(1) as u32;
    let mut questions = needed.div_ceil(study_days).clamp(25, 150);
    let note;
    if let Some((label, _)) = exam {
        if days_left < 0 {
            note = "Appelli passati: ripasso libero.".to_string();
        } else if days_left <= SIM_DAYS {
            questions = 93;
            note = format!(
                "{} tra {days_left} giorni: oggi una simulazione per materia (31 domande, 50 minuti) e ripasso degli errori.",
                label
            );
        } else {
            note = format!(
                "Mancano {days_left} giorni al {label}: circa {questions} domande al giorno per arrivare a {TARGET_ATTEMPTS} tentativi \
                 su ogni argomento, lasciando gli ultimi {SIM_DAYS} giorni alle simulazioni."
            );
        }
    } else {
        note = format!("Circa {questions} domande al giorno.");
    }
    let per = if picked.is_empty() { 0 } else { (questions as usize).div_ceil(picked.len()) as u32 };
    for p in &mut picked {
        p.target = per.max(5);
    }
    let avg = if progress.avg_secs > 0.0 { progress.avg_secs } else { pace };
    let minutes = ((questions as f64 * avg + cards_due as f64 * 20.0) / 60.0).round() as u32;
    DayPlan { days_left, questions, minutes, cards_due, note, suggestions: picked }
}

#[cfg(test)]
mod sync_tests {
    use super::*;

    #[test]
    fn goals_follow_the_newest_plan_unless_changed_by_hand() {
        let dir = std::env::temp_dir().join(format!("goals-plan-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = crate::store::Store::open(&dir).unwrap();
        let syl = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/esempio/content/syllabus.json"
        ))
        .unwrap();
        let content = Content::from_files([("content/syllabus.json", syl.as_str())]);
        let day = NaiveDate::from_ymd_opt(2026, 11, 11).unwrap();
        let plan = |at: &str, topics: &[&str]| {
            let items: Vec<String> = topics.iter().map(|t| format!(r#"{{"topic":"{t}","questions":12}}"#)).collect();
            serde_json::from_str::<crate::schedule::Schedule>(&format!(
                r#"{{"updated_at":"{at}","days":{{"2026-11-11":{{"topics":[{}]}}}}}}"#,
                items.join(",")
            ))
            .unwrap()
        };
        let files = || crate::vfs::list_dir(&store.mirror_path(&format!("{GOALS_DIR}/2026-11-11")).unwrap()).len();
        let a = plan("2026-11-10T20:00:00Z", &["mat-u1-t1"]);
        let b = plan("2026-11-11T09:00:00Z", &["sci-u1-t1", "mat-u1-t2", "nessuno"]);
        // senza obiettivi: dal piano; poi allineati
        assert_eq!(plan_sync(None, &a, &content, day), PlanSync::Regenerate);
        Goals::from_plan(&a, &content, day).unwrap().record_from_plan(&store).unwrap();
        let g = Goals::latest(&store, day).unwrap();
        assert_eq!(plan_sync(Some(&g), &a, &content, day), PlanSync::Keep);
        // 1. obiettivi dal piano A, arriva il piano B: passano a B (argomenti sconosciuti esclusi)
        assert_eq!(plan_sync(Some(&g), &b, &content, day), PlanSync::Regenerate);
        Goals::from_plan(&b, &content, day).unwrap().record_from_plan(&store).unwrap();
        let g = Goals::latest(&store, day).unwrap();
        assert_eq!(g.topics, ["sci-u1-t1", "mat-u1-t2"]);
        assert_eq!(g.targets, [12, 12]);
        assert_eq!(plan_sync(Some(&g), &b, &content, day), PlanSync::Keep);
        // 2. cambiati a mano: restano, con l'avviso, anche quando arriva un piano più nuovo
        let mut hand = g.clone();
        hand.topics.push("mat-u1-t1".into());
        hand.targets.push(10);
        hand.record(&store).unwrap();
        let g = Goals::latest(&store, day).unwrap();
        assert_eq!((g.from_plan, g.topics.len()), (None, 3));
        assert_eq!(plan_sync(Some(&g), &b, &content, day), PlanSync::Diverged);
        let c = plan("2026-11-11T12:00:00Z", &["sci-u1-t2"]);
        assert_eq!(plan_sync(Some(&g), &c, &content, day), PlanSync::Diverged);
        // a mano ma uguali al piano (stessi argomenti): niente avviso
        let mut same = Goals::from_plan(&c, &content, day).unwrap();
        same.targets = vec![30];
        assert_eq!(plan_sync(Some(&Goals { from_plan: None, ..same }), &c, &content, day), PlanSync::Keep);
        // 3. «Riallinea al piano»: una versione nuova, le vecchie restano
        let before = files();
        Goals::from_plan(&c, &content, day).unwrap().record_from_plan(&store).unwrap();
        assert_eq!(files(), before + 1);
        let g = Goals::latest(&store, day).unwrap();
        assert_eq!((g.topics.clone(), g.from_plan), (vec!["sci-u1-t2".to_string()], Some(c.updated_at)));
        assert_eq!(plan_sync(Some(&g), &c, &content, day), PlanSync::Keep);
        // piano senza argomenti per oggi: non si tocca niente
        let empty = plan("2026-11-11T13:00:00Z", &[]);
        assert_eq!(plan_sync(None, &empty, &content, day), PlanSync::Keep);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn goal_versions_in_the_same_millisecond_are_all_kept() {
        let dir = std::env::temp_dir().join(format!("goals-ms-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = crate::store::Store::open(&dir).unwrap();
        let mut g = Goals { date: "2026-11-11".into(), topics: vec!["mat-u1-t1".into()], ..Default::default() };
        // stesso istante: ogni versione ha comunque il suo file (prima l'ultima copriva le altre)
        let now = chrono::Utc::now();
        for _ in 0..5 {
            g.write_at(&store, now).unwrap();
        }
        let n = crate::vfs::list_dir(&store.mirror_path(&format!("{GOALS_DIR}/2026-11-11")).unwrap()).len();
        assert_eq!(n, 5);
        assert_eq!(store.outbox().len(), 5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn review_of_day_keeps_topics_trained_today() {
        use crate::progress::Attempt;
        use chrono::TimeZone;
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/esempio/content/");
        let syl = std::fs::read_to_string(format!("{root}syllabus.json")).unwrap();
        let qs = std::fs::read_to_string(format!("{root}questions/esempio.json")).unwrap();
        let content = Content::from_files([
            ("content/syllabus.json", syl.as_str()),
            ("content/questions/esempio.json", qs.as_str()),
        ]);
        let today = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let at = |d: NaiveDate| {
            Local.from_local_datetime(&d.and_hms_opt(10, 0, 0).unwrap()).unwrap().with_timezone(&chrono::Utc)
        };
        let a = |d| Attempt { at: at(d), score: 1.0, ..Default::default() };
        let mut h = History::default();
        // mat-u1-t1: fermo da 4 giorni, poi ripassato oggi; mat-u1-t2: fermo da 3 giorni;
        // sci-u1-t1: visto ieri (non ancora da ripassare)
        h.questions.insert("es-mat-q001".into(), vec![a(today - chrono::Days::new(4)), a(today)]);
        h.questions.insert("es-mat-q003".into(), vec![a(today - chrono::Days::new(3))]);
        h.questions.insert("es-sci-q001".into(), vec![a(today - chrono::Days::new(1))]);
        let progress = crate::progress::compute(&content, &h, None);
        let ids = |v: Vec<ReviewDue>| {
            let mut v: Vec<String> = v.into_iter().map(|r| r.topic).collect();
            v.sort();
            v
        };
        // il ripasso distanziato di adesso lo toglie, quello del giorno no (con i giorni di prima)
        assert_eq!(ids(review_due(&content, &progress, &h, today, 2, 4)), ["mat-u1-t2"]);
        let day = review_of_day(&content, &progress, &h, today, 2, 4);
        assert_eq!(day.iter().find(|r| r.topic == "mat-u1-t1").map(|r| r.days), Some(4));
        assert_eq!(ids(day), ["mat-u1-t1", "mat-u1-t2"]);
        // domani è di nuovo fermo da un giorno solo
        let tomorrow = today + chrono::Days::new(1);
        assert_eq!(ids(review_of_day(&content, &progress, &h, tomorrow, 2, 4)), ["mat-u1-t2", "sci-u1-t1"]);
    }

    #[test]
    fn minutes_on_counts_answers_reading_and_books_but_caps_each_question() {
        use crate::progress::Attempt;
        use chrono::TimeZone;
        let day = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let at = Local.from_local_datetime(&day.and_hms_opt(10, 0, 0).unwrap()).unwrap().with_timezone(&chrono::Utc);
        let yesterday = at - chrono::Duration::days(1);
        let mut h = History::default();
        let a = |at, secs, read_secs| Attempt { at, secs, read_secs, ..Default::default() };
        h.questions.insert("q1".into(), vec![a(at, 90, 30), a(yesterday, 600, 0)]);
        // domanda lasciata aperta un'ora: contano 10 minuti
        h.questions.insert("q2".into(), vec![a(at, 3600, 0)]);
        // lettura della correzione oltre il limite, sommata alla risposta: sempre 10 minuti al massimo
        h.questions.insert("q3".into(), vec![a(at, 500, 300)]);
        h.cards.insert("c1".into(), vec![a(at, 60, 0)]);
        // 2 + 10 + 10 + 1 = 23 minuti, più 7 di libro
        assert_eq!(minutes_on(&h, 0, day), 23);
        assert_eq!(minutes_on(&h, 420, day), 30);
        assert_eq!(minutes_on(&h, 0, day - chrono::Days::new(1)), 10);
    }

    #[test]
    fn latest_wins_across_devices() {
        let dir = std::env::temp_dir().join(format!("goals-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = crate::store::Store::open(&dir).unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 11, 11).unwrap();
        let mut local =
            Goals { date: "2026-11-11".into(), topics: vec!["a".into()], targets: vec![10], ..Default::default() };
        local.record(&store).unwrap();
        assert_eq!(Goals::latest(&store, day).unwrap().topics, vec!["a".to_string()]);
        // versione più recente arrivata da un altro dispositivo
        let other = Goals {
            date: "2026-11-11".into(),
            topics: vec!["b".into()],
            targets: vec![12],
            confirmed_at: None,
            updated_at: Some(local.updated_at.unwrap() + chrono::Duration::minutes(5)),
            from_plan: None,
        };
        store
            .write_mirror("progress/goals/2026-11-11/x.json", serde_json::to_string(&other).unwrap().as_bytes())
            .unwrap();
        assert_eq!(Goals::latest(&store, day).unwrap().topics, vec!["b".to_string()]);
        // cancellazione locale successiva
        std::thread::sleep(std::time::Duration::from_millis(5));
        let mut gone = Goals::cleared("2026-11-11");
        gone.updated_at = Some(chrono::Utc::now() + chrono::Duration::minutes(10));
        store
            .write_mirror("progress/goals/2026-11-11/y.json", serde_json::to_string(&gone).unwrap().as_bytes())
            .unwrap();
        assert!(Goals::latest(&store, day).unwrap().topics.is_empty());
        assert!(store.outbox().iter().any(|(_, e)| e.path.starts_with("progress/goals/2026-11-11/")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
