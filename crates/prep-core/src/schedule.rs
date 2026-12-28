//! Piano degli obiettivi per i giorni che vengono (settimana e mese): quali argomenti studiare
//! ogni giorno fino all'appello, i giorni di simulazione e qualche traguardo misurabile.
//!
//! Lo scrivono l'app (proposta automatica e modifiche a mano) o l'assistente AI che gestisce il
//! repository. Ogni modifica è un file nuovo in `progress/plan/` (come gli obiettivi del giorno):
//! vale la versione con `updated_at` più recente. Le versioni dal futuro (oltre qualche minuto)
//! non contano, così un orologio sbagliato non blocca le modifiche successive.
//!
//! Il piano non sostituisce gli obiettivi di oggi (`progress/goals/`): ne è la proposta. I giorni
//! passati si spuntano dallo storico delle risposte.

use crate::content::Content;
use crate::plan::{candidates, done_on, Candidate};
use crate::progress::{History, Progress};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Cartella del repository con le versioni del piano.
pub const PLAN_DIR: &str = "progress/plan";
/// Una versione con `updated_at` oltre questo margine nel futuro non conta.
const MAX_FUTURE_SECS: i64 = 600;
const MAX_DAYS: usize = 400;
const MAX_ITEMS: usize = 30;
const MAX_TEXT: usize = 600;
/// Domande al massimo per argomento in un giorno (oltre, meglio dividerle su più giorni).
const CHUNK: u32 = 30;
/// Argomenti al massimo in un giorno, e per materia.
const PER_DAY: usize = 5;
const PER_SUBJECT: usize = 2;
/// Parte del tempo di ogni giorno lasciata al ripasso (domande sbagliate, ripetizione distanziata).
const REVIEW_SHARE: f64 = 0.15;
/// Minuti al giorno quando non si sa niente (né impostati né dallo storico).
const DEFAULT_MINUTES: u32 = 90;

fn default_sim() -> u32 {
    3
}
fn yes() -> bool {
    true
}

/// Domande spostate (o che restano nel piano ricalibrato) e domande rimaste senza posto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RollReport {
    pub moved: u32,
    pub cut: u32,
}

/// Un argomento in un giorno del piano.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlanItem {
    pub topic: String,
    /// domande previste quel giorno
    pub questions: u32,
    /// perché è lì (es. «padronanza 22%», «mai affrontato»)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

/// Un giorno del piano.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlanDay {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topics: Vec<PlanItem>,
    /// domande di ripasso (sbagliate, insicure, ripetizione distanziata)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub review: u32,
    /// giorno di simulazione d'esame
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sim: bool,
    /// giorno di riposo (o quasi)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rest: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

/// Un traguardo misurabile entro una data.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Milestone {
    /// «subject» (padronanza di una materia), «coverage» (ogni argomento visto `target` volte),
    /// «sims» (simulazioni complete)
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subject: String,
    pub target: f64,
    /// entro quando (AAAA-MM-GG)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
}

/// Il piano (una versione).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Schedule {
    #[serde(default = "one")]
    pub schema: u32,
    pub updated_at: DateTime<Utc>,
    /// chi l'ha scritto: «app», «Claude (chat)», …
    #[serde(default)]
    pub by: String,
    /// titolo della proposta (es. «Prima Chimica, poi le simulazioni») e perché, in 1-3 frasi
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub why: String,
    /// minuti disponibili per giorno della settimana, lunedì..domenica (0 = non impostato: si
    /// usa lo storico)
    #[serde(default)]
    pub week_minutes: [u32; 7],
    /// minuti per giorno su cui è stato calcolato il piano (quelli impostati, o quelli che
    /// servono per arrivare in fondo prima dell'appello)
    #[serde(default)]
    pub plan_minutes: [u32; 7],
    /// giorni di simulazione prima di ogni appello
    #[serde(default = "default_sim")]
    pub sim_days: u32,
    /// i giorni saltati si ridistribuiscono da soli sui giorni dopo
    #[serde(default = "yes")]
    pub auto: bool,
    /// fino a che giorno (compreso) i giorni passati sono già stati ridistribuiti
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rolled_until: String,
    #[serde(default)]
    pub days: BTreeMap<String, PlanDay>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub milestones: Vec<Milestone>,
}

fn one() -> u32 {
    1
}

pub fn day_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn parse_day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn clip(s: &mut String) {
    if s.chars().count() > MAX_TEXT {
        *s = s.chars().take(MAX_TEXT).collect();
    }
}

impl Schedule {
    /// Tiene solo ciò che ha senso: argomenti che esistono, numeri e testi entro limiti
    /// ragionevoli (il file può venire da un'AI o da un altro dispositivo).
    pub fn sanitize(&mut self, content: &Content) {
        clip(&mut self.title);
        clip(&mut self.why);
        clip(&mut self.by);
        self.sim_days = self.sim_days.min(14);
        for m in &mut self.week_minutes {
            *m = (*m).min(16 * 60);
        }
        self.days.retain(|k, _| parse_day(k).is_some());
        while self.days.len() > MAX_DAYS {
            let last = self.days.keys().next_back().cloned();
            if let Some(k) = last {
                self.days.remove(&k);
            }
        }
        for d in self.days.values_mut() {
            d.topics.retain(|i| content.topic_ref(&i.topic).is_some() && i.questions > 0);
            d.topics.truncate(MAX_ITEMS);
            for i in &mut d.topics {
                i.questions = i.questions.min(300);
                clip(&mut i.why);
            }
            d.review = d.review.min(300);
            clip(&mut d.note);
        }
        self.milestones.retain(|m| matches!(m.kind.as_str(), "subject" | "coverage" | "sims"));
        self.milestones.truncate(8);
        for m in &mut self.milestones {
            clip(&mut m.text);
            m.target = if m.target.is_finite() { m.target.clamp(0.0, 1000.0) } else { 0.0 };
        }
    }

    /// Versione più recente tra quelle in `progress/plan/` (sanificata), o nessuna.
    pub fn latest(store: &crate::store::Store, content: &Content, now: DateTime<Utc>) -> Option<Schedule> {
        Schedule::latest_in(&store.mirror_path(PLAN_DIR)?, content, now)
    }

    /// Come [`Schedule::latest`], dalla cartella `dir` (per `prep plan` su un repository).
    pub fn latest_in(dir: &std::path::Path, content: &Content, now: DateTime<Utc>) -> Option<Schedule> {
        let dir = dir.to_path_buf();
        let mut best: Option<(DateTime<Utc>, String, Schedule)> = None;
        for p in crate::vfs::list_dir(&dir) {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if !name.ends_with(".json") {
                continue;
            }
            let Ok(t) = crate::vfs::read_to_string(&p) else { continue };
            let Ok(s) = serde_json::from_str::<Schedule>(&t) else { continue };
            if s.updated_at > now + Duration::seconds(MAX_FUTURE_SECS) {
                continue;
            }
            // a parità di istante decide il nome del file (deterministico su ogni dispositivo)
            let newer = best.as_ref().is_none_or(|(at, n, _)| (s.updated_at, &name) > (*at, n));
            if newer {
                best = Some((s.updated_at, name, s));
            }
        }
        best.map(|(_, _, mut s)| {
            s.sanitize(content);
            s
        })
    }

    /// Salva una versione nuova (un file in più, mai sovrascritto): `updated_at` è adesso, o un
    /// secondo dopo l'ultima versione se l'orologio è indietro.
    pub fn record(&mut self, store: &crate::store::Store, content: &Content, by: &str) -> std::io::Result<()> {
        let now = Utc::now();
        let last = Schedule::latest(store, content, now).map(|s| s.updated_at);
        self.updated_at = match last {
            Some(l) if l >= now => l + Duration::seconds(1),
            _ => now,
        };
        if !by.is_empty() {
            self.by = by.to_string();
        }
        let stamp = self.updated_at.format("%Y%m%dT%H%M%S%3fZ");
        let slug: String =
            if self.by.to_lowercase().contains("app") || self.by.is_empty() { "app" } else { "ai" }.into();
        let path = format!("{PLAN_DIR}/{stamp}-{slug}.json");
        let id = format!("plan-{stamp}");
        let n = self.days.values().filter(|d| !d.topics.is_empty() || d.sim).count();
        store.record_file(&id, path, serde_json::to_string_pretty(self)?.into_bytes(), &format!("piano: {n} giorni"))
    }

    pub fn day(&self, d: NaiveDate) -> Option<&PlanDay> {
        self.days.get(&day_key(d))
    }

    /// Domande previste un giorno (argomenti + ripasso).
    pub fn planned(&self, d: NaiveDate) -> u32 {
        self.day(d).map(|p| p.topics.iter().map(|i| i.questions).sum::<u32>() + p.review).unwrap_or(0)
    }

    /// Giorni saltati (prima di `today`, dopo l'ultima ridistribuzione): le domande non fatte
    /// passano ai giorni dopo, a partire da oggi, dove c'è posto (al più `CHUNK` per argomento al
    /// giorno; `caps` = minuti per l'esame in quel giorno). Non toglie né cambia gli argomenti già nei giorni futuri. `true` se ha spostato.
    pub fn roll_missed(
        &mut self,
        content: &Content,
        h: &History,
        today: NaiveDate,
        caps: &dyn Fn(NaiveDate) -> u32,
        secs: f64,
    ) -> bool {
        self.roll_missed_report(content, h, today, caps, secs).moved > 0
    }

    /// Come [`Schedule::roll_missed`], con quante domande sono state spostate e quante non hanno
    /// trovato posto prima della fine del piano.
    pub fn roll_missed_report(
        &mut self,
        content: &Content,
        h: &History,
        today: NaiveDate,
        caps: &dyn Fn(NaiveDate) -> u32,
        secs: f64,
    ) -> RollReport {
        let mut rep = RollReport::default();
        let from = parse_day(&self.rolled_until).map(|d| d + Duration::days(1));
        let past: Vec<NaiveDate> = self
            .days
            .keys()
            .filter_map(|k| parse_day(k))
            .filter(|d| *d < today && from.is_none_or(|f| *d >= f))
            .collect();
        if past.is_empty() {
            return rep;
        }
        let mut left: Vec<(String, u32, String)> = Vec::new();
        for d in &past {
            let done = done_on(content, h, *d);
            if let Some(p) = self.days.get(&day_key(*d)) {
                for i in &p.topics {
                    let did = done.get(&i.topic).copied().unwrap_or(0);
                    if did < i.questions {
                        left.push((i.topic.clone(), i.questions - did, i.why.clone()));
                    }
                }
            }
        }
        self.rolled_until = day_key(today - Duration::days(1));
        if left.is_empty() {
            return rep;
        }
        let last = self.days.keys().filter_map(|k| parse_day(k)).max().unwrap_or(today).max(today);
        for (topic, mut q, why) in left {
            let mut d = today;
            while q > 0 && d <= last {
                let cap = minutes_to_questions(caps(d), secs);
                let p = self.days.entry(day_key(d)).or_default();
                if p.sim || p.rest {
                    d += Duration::days(1);
                    continue;
                }
                let used: u32 = p.topics.iter().map(|i| i.questions).sum::<u32>() + p.review;
                let room = cap.saturating_sub(used);
                if room == 0 {
                    d += Duration::days(1);
                    continue;
                }
                let already: u32 = p.topics.iter().find(|i| i.topic == topic).map_or(0, |i| i.questions);
                let take = q.min(room).min(CHUNK.saturating_sub(already));
                if take == 0 {
                    d += Duration::days(1);
                    continue;
                }
                match p.topics.iter_mut().find(|i| i.topic == topic) {
                    Some(i) => i.questions += take,
                    None => p.topics.push(PlanItem { topic: topic.clone(), questions: take, why: why.clone() }),
                }
                q -= take;
                rep.moved += take;
                if q > 0 {
                    d += Duration::days(1);
                }
            }
            rep.cut += q;
        }
        rep
    }

    /// Giorni di studio saltati: prima di `today` e dopo l'ultima ridistribuzione, con argomenti
    /// in programma e nessuna domanda fatta.
    pub fn missed_days(&self, content: &Content, h: &History, today: NaiveDate) -> u32 {
        let from = parse_day(&self.rolled_until).map(|d| d + Duration::days(1));
        self.days
            .iter()
            .filter_map(|(k, p)| parse_day(k).map(|d| (d, p)))
            .filter(|(d, p)| *d < today && from.is_none_or(|f| *d >= f) && !p.topics.is_empty())
            .filter(|(d, _)| done_on(content, h, *d).values().sum::<u32>() == 0)
            .count() as u32
    }

    /// Ripartenza dopo una pausa («Ricalibra»): i giorni da oggi si rifanno con [`propose`] con
    /// gli stessi minuti e giorni di simulazione; restano i giorni passati e quelli di
    /// simulazione o di riposo già nel piano. Se il tempo non basta restano fuori per primi gli
    /// argomenti già sopra il 70% e, a parità, quelli che pesano meno all'esame. Il rapporto dice
    /// quante domande ci sono da oggi e quante, che servirebbero, non ci stanno.
    pub fn restart(&self, inp: &Inputs) -> (Schedule, RollReport) {
        let today = inp.today;
        let mut cands = candidates(inp.content, inp.progress, inp.history, today);
        for c in &mut cands {
            if c.mastery > 0.7 {
                c.s.score -= 1.0;
            }
        }
        cands.sort_by(|a, b| b.s.score.partial_cmp(&a.s.score).unwrap_or(std::cmp::Ordering::Equal));
        let same = Inputs {
            content: inp.content,
            progress: inp.progress,
            history: inp.history,
            today,
            exams: inp.exams.clone(),
            minutes: self.week_minutes,
            sim_days: self.sim_days,
            variant: 0,
        };
        let (mut s, left) = propose_with(&same, cands);
        let mut dropped = 0;
        for (k, old) in &self.days {
            let Some(d) = parse_day(k) else { continue };
            if d < today {
                s.days.insert(k.clone(), old.clone());
            } else if old.sim || old.rest {
                if let Some(n) = s.days.get(k) {
                    dropped += n.topics.iter().map(|i| i.questions).sum::<u32>();
                }
                s.days.insert(k.clone(), PlanDay { topics: vec![], ..old.clone() });
            }
        }
        s.by = "app (ripartenza)".into();
        // domande del nuovo piano da oggi; tagliate = quelle che servirebbero ma non ci stanno, più
        // quelle tolte dai giorni di simulazione o di riposo
        let after: u32 = s
            .days
            .iter()
            .filter(|(k, _)| parse_day(k).is_some_and(|d| d >= today))
            .map(|(_, p)| p.topics.iter().map(|i| i.questions).sum::<u32>())
            .sum();
        (s, RollReport { moved: after, cut: left + dropped })
    }
}

fn minutes_to_questions(minutes: u32, secs: f64) -> u32 {
    ((minutes as f64 * 60.0) / secs.max(10.0)).floor() as u32
}

/// Minuti di studio per giorno della settimana (lunedì..domenica) nelle ultime 4 settimane, dalle
/// risposte cronometrate: la media dei giorni di quel tipo, arrotondata ai 5 minuti.
pub fn usual_minutes(h: &History, today: NaiveDate) -> [u32; 7] {
    let start = today - Duration::days(28);
    let mut per_day: HashMap<NaiveDate, u64> = HashMap::new();
    for a in h.questions.values().chain(h.cards.values()).flatten().chain(&h.drill) {
        let d = a.at.with_timezone(&chrono::Local).date_naive();
        if d >= start && d < today {
            *per_day.entry(d).or_default() += a.spent(600);
        }
    }
    let mut out = [0u32; 7];
    for (wd, o) in out.iter_mut().enumerate() {
        let total: u64 =
            per_day.iter().filter(|(d, _)| d.weekday().num_days_from_monday() as usize == wd).map(|(_, s)| *s).sum();
        let mins = total as f64 / 60.0 / 4.0;
        *o = ((mins / 5.0).round() * 5.0) as u32;
    }
    out
}

/// Minuti di un giorno, da quelli per giorno della settimana.
pub fn on_week(m: [u32; 7]) -> impl Fn(NaiveDate) -> u32 {
    move |d| m[d.weekday().num_days_from_monday() as usize]
}

/// Minuti da usare per giorno: quelli impostati, altrimenti lo storico, altrimenti 90.
pub fn effective_minutes(set: &[u32; 7], usual: &[u32; 7]) -> [u32; 7] {
    let any_usual = usual.iter().any(|m| *m > 0);
    let mut out = [0u32; 7];
    for i in 0..7 {
        out[i] = if set[i] > 0 {
            set[i]
        } else if any_usual {
            usual[i].max(20)
        } else {
            DEFAULT_MINUTES
        };
    }
    out
}

/// Cosa serve per proporre un piano.
pub struct Inputs<'a> {
    pub content: &'a Content,
    pub progress: &'a Progress,
    pub history: &'a History,
    pub today: NaiveDate,
    /// appelli futuri, in ordine (etichetta, giorno)
    pub exams: Vec<(String, NaiveDate)>,
    /// minuti impostati per giorno della settimana (0 = automatico: quelli che servono per
    /// coprire tutto prima dell'appello, tra 45 minuti e 8 ore)
    pub minutes: [u32; 7],
    pub sim_days: u32,
    /// variante (0 = la migliore; «Un'altra proposta» ne prova altre)
    pub variant: u32,
}

/// Proposta del piano da oggi al prossimo appello (e, se c'è entro 45 giorni, al successivo):
/// gli argomenti più urgenti per primi, al più 2 per materia e 5 al giorno, divisi in blocchi di
/// al più 30 domande su giorni diversi; una parte di ogni giorno al ripasso; gli ultimi
/// `sim_days` giorni prima di ogni appello alle simulazioni.
pub fn propose(inp: &Inputs) -> Schedule {
    propose_with(inp, candidates(inp.content, inp.progress, inp.history, inp.today)).0
}

/// [`propose`] con gli argomenti candidati già ordinati da chi chiama; in più le domande che non
/// hanno trovato posto prima dell'appello.
fn propose_with(inp: &Inputs, mut cands: Vec<Candidate>) -> (Schedule, u32) {
    // varianti: si scambia l'ordine delle materie a parità quasi esatta, e si alterna chi apre
    if inp.variant > 0 && !cands.is_empty() {
        let mut subjects: Vec<String> = Vec::new();
        for c in &cands {
            if !subjects.contains(&c.subject_id) {
                subjects.push(c.subject_id.clone());
            }
        }
        let k = inp.variant as usize % subjects.len().max(1);
        subjects.rotate_left(k);
        for c in &mut cands {
            let pos = subjects.iter().position(|s| *s == c.subject_id).unwrap_or(0);
            c.s.score += 0.12 * (subjects.len() - pos) as f64;
        }
        cands.sort_by(|a, b| b.s.score.partial_cmp(&a.s.score).unwrap_or(std::cmp::Ordering::Equal));
    }
    let secs = {
        let timed: Vec<f64> = cands.iter().map(|c| c.secs).collect();
        if timed.is_empty() {
            90.0
        } else {
            timed.iter().sum::<f64>() / timed.len() as f64
        }
    };
    // orizzonte: fino al primo appello (e al secondo se vicino); senza date, 4 settimane
    let mut ends: Vec<(String, NaiveDate)> = inp.exams.iter().filter(|(_, d)| *d > inp.today).cloned().collect();
    ends.sort_by_key(|(_, d)| *d);
    if ends.len() > 1 && (ends[1].1 - ends[0].1).num_days() > 45 {
        ends.truncate(1);
    }
    ends.truncate(2);
    let horizon_end = ends.last().map(|(_, d)| *d - Duration::days(1)).unwrap_or(inp.today + Duration::days(27));
    let exam_days: Vec<NaiveDate> = ends.iter().map(|(_, d)| *d).collect();
    // minuti automatici: il necessario per coprire ciò che manca nei giorni di studio
    let study_n = {
        let mut n = 0i64;
        let mut x = inp.today;
        while x <= horizon_end {
            if !exam_days.contains(&x)
                && !(1..=inp.sim_days as i64).any(|k| exam_days.iter().any(|e| *e - Duration::days(k) == x))
            {
                n += 1;
            }
            x += Duration::days(1);
        }
        n.max(1)
    };
    let need_secs: f64 = cands.iter().map(|c| c.need as f64 * c.secs).sum();
    let auto =
        ((need_secs / 60.0 / study_n as f64 / (1.0 - REVIEW_SHARE) / 15.0).ceil() * 15.0).clamp(45.0, 480.0) as u32;
    let minutes: [u32; 7] = std::array::from_fn(|i| if inp.minutes[i] > 0 { inp.minutes[i] } else { auto });
    let sim_days: Vec<NaiveDate> = ends
        .iter()
        .flat_map(|(_, d)| (1..=inp.sim_days as i64).map(move |k| *d - Duration::days(k)))
        .filter(|d| *d >= inp.today)
        .collect();

    let mut need: Vec<(Candidate, u32)> = cands.into_iter().map(|c| (c.clone(), c.need)).collect();
    let mut last_day_of: HashMap<String, NaiveDate> = HashMap::new();
    let mut days: BTreeMap<String, PlanDay> = BTreeMap::new();
    let mut d = inp.today;
    while d <= horizon_end {
        let wd = d.weekday().num_days_from_monday() as usize;
        let cap = minutes_to_questions(minutes[wd], secs);
        let mut p = PlanDay::default();
        if exam_days.contains(&d) {
            p.rest = true;
            p.note =
                ends.iter().find(|(_, x)| *x == d).map(|(l, _)| format!("{l}: in bocca al lupo")).unwrap_or_default();
            days.insert(day_key(d), p);
            d += Duration::days(1);
            continue;
        }
        if sim_days.contains(&d) {
            p.sim = true;
            p.review = (cap as f64 * 0.3).round() as u32;
            p.note = "Simulazione completa, poi ripasso degli errori".into();
            days.insert(day_key(d), p);
            d += Duration::days(1);
            continue;
        }
        if cap < 10 {
            p.rest = true;
            p.review = cap;
            days.insert(day_key(d), p);
            d += Duration::days(1);
            continue;
        }
        let review = (cap as f64 * REVIEW_SHARE).round() as u32;
        let mut room = cap.saturating_sub(review);
        let mut per_subject: HashMap<String, usize> = HashMap::new();
        // due passate: prima chi non è stato in programma ieri (distanziare), poi chiunque
        for pass in 0..2 {
            for (c, left) in need.iter_mut() {
                if p.topics.len() >= PER_DAY || room < 5 {
                    break;
                }
                if *left == 0 || p.topics.iter().any(|i| i.topic == c.s.topic) {
                    continue;
                }
                let yesterday = last_day_of.get(&c.s.topic).is_some_and(|x| (d - *x).num_days() <= 1);
                if pass == 0 && yesterday {
                    continue;
                }
                let k = per_subject.entry(c.subject_id.clone()).or_default();
                if *k >= PER_SUBJECT {
                    continue;
                }
                let take = (*left).min(CHUNK).min(room);
                if take < 5 && *left >= 5 {
                    continue;
                }
                *k += 1;
                *left -= take;
                room -= take;
                last_day_of.insert(c.s.topic.clone(), d);
                p.topics.push(PlanItem {
                    topic: c.s.topic.clone(),
                    questions: take,
                    why: c.s.reasons.first().cloned().unwrap_or_default(),
                });
            }
        }
        // tutto coperto: il tempo che resta va al ripasso
        p.review = review + if p.topics.is_empty() { room } else { 0 };
        days.insert(day_key(d), p);
        d += Duration::days(1);
    }

    // titolo e perché, dai numeri
    let mut share: BTreeMap<String, u32> = BTreeMap::new();
    for p in days.values() {
        for i in &p.topics {
            if let Some(s) = inp.content.subject_of_topic(&i.topic) {
                *share.entry(s.name.clone()).or_default() += i.questions;
            }
        }
    }
    let top = share.iter().max_by_key(|(_, q)| **q).map(|(n, _)| n.clone());
    let weakest = inp
        .progress
        .subjects
        .iter()
        .filter(|s| s.units.iter().any(|u| u.topics.iter().any(|t| t.questions > 0)))
        .min_by(|a, b| a.mastery.partial_cmp(&b.mastery).unwrap_or(std::cmp::Ordering::Equal));
    let study_days = days.values().filter(|p| !p.sim && !p.rest).count();
    let topics_n = need.iter().filter(|(c, _)| c.need > 0).count();
    let title = match (&top, sim_days.is_empty()) {
        (Some(t), false) => format!("Prima {t}, poi le simulazioni"),
        (Some(t), true) => format!("Prima {t}"),
        (None, _) => "Ripasso".to_string(),
    };
    let mut why = format!("{topics_n} argomenti da portare avanti in {study_days} giorni di studio");
    if let Some(w) = weakest {
        why.push_str(&format!("; {} è la più scoperta ({:.0}%)", w.name, w.mastery * 100.0));
    }
    why.push('.');
    if let Some((label, _)) = ends.first() {
        if !sim_days.is_empty() {
            why.push_str(&format!(" Gli ultimi {} giorni prima del {label} sono per le simulazioni.", inp.sim_days));
        }
    }
    let lightest = (0..7).min_by_key(|i| minutes[*i]).unwrap_or(4);
    if minutes[lightest] + 20 < *minutes.iter().max().unwrap_or(&0) {
        why.push_str(&format!(" {} leggero: {}.", WEEKDAYS[lightest], fmt_minutes(minutes[lightest])));
    }
    if inp.minutes.contains(&0) {
        why.push_str(&format!(" Per arrivare in fondo servono circa {} al giorno.", fmt_minutes(auto)));
    }

    // traguardi: la materia più scoperta, la copertura degli argomenti, le simulazioni
    let by = ends.first().map(|(_, d)| day_key(*d)).unwrap_or_else(|| day_key(horizon_end));
    let mut milestones = Vec::new();
    if let Some(w) = weakest {
        let target = ((w.mastery + 0.17).min(0.85) * 20.0).round() / 20.0;
        milestones.push(Milestone {
            kind: "subject".into(),
            subject: w.id.clone(),
            target,
            by: by.clone(),
            text: format!("{} oltre il {:.0}%", w.name, target * 100.0),
        });
    }
    milestones.push(Milestone {
        kind: "coverage".into(),
        target: 6.0,
        by: by.clone(),
        text: "Ogni argomento visto 6 volte".into(),
        ..Default::default()
    });
    if !sim_days.is_empty() {
        milestones.push(Milestone {
            kind: "sims".into(),
            target: inp.sim_days as f64,
            by,
            text: format!("{} simulazioni complete", inp.sim_days),
            ..Default::default()
        });
    }
    let left: u32 = need.iter().map(|(_, l)| *l).sum();
    (
        Schedule {
            schema: 1,
            updated_at: Utc::now(),
            by: "app".into(),
            title,
            why,
            week_minutes: inp.minutes,
            plan_minutes: minutes,
            sim_days: inp.sim_days,
            auto: true,
            rolled_until: day_key(inp.today - Duration::days(1)),
            days,
            milestones,
        },
        left,
    )
}

/// «45 min», «1 h», «2 h 30».
pub fn fmt_minutes(m: u32) -> String {
    match (m / 60, m % 60) {
        (0, r) => format!("{r} min"),
        (h, 0) => format!("{h} h"),
        (h, r) => format!("{h} h {r:02}"),
    }
}

pub const WEEKDAYS: [&str; 7] = ["Lunedì", "Martedì", "Mercoledì", "Giovedì", "Venerdì", "Sabato", "Domenica"];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    fn content() -> Content {
        let syl = r#"{"schema":1,"title":"T","exam":{"questions":3,"mcq":2,"fill":1,"options":5,"minutes":10,"correct":1,"wrong":0,"omitted":0,"pass":1},
            "subjects":[
              {"id":"chi","name":"Chimica","units":[{"id":"chi-u1","n":1,"name":"U1","cfu":3,"topics":[{"id":"chi-u1-t1","name":"Legami"},{"id":"chi-u1-t2","name":"Acidi"}]}]},
              {"id":"bio","name":"Biologia","units":[{"id":"bio-u1","n":1,"name":"U1","cfu":2,"topics":[{"id":"bio-u1-t1","name":"DNA"}]}]}]}"#;
        let mut qs = Vec::new();
        for t in ["chi-u1-t1", "chi-u1-t2", "bio-u1-t1"] {
            for i in 0..8 {
                qs.push(format!(
                    r#"{{"id":"{t}-q{i}","topic":"{t}","type":"fill","text":"Domanda numero {i}","answers":["x"],"explanation":"e"}}"#
                ));
            }
        }
        let q = format!(r#"{{"schema":1,"questions":[{}]}}"#, qs.join(","));
        Content::from_files([("content/syllabus.json", syl), ("content/questions/q.json", q.as_str())])
    }

    #[test]
    fn proposal_spreads_topics_and_keeps_sim_days() {
        let c = content();
        let h = History::default();
        let p = crate::progress::compute(&c, &h, None);
        let today = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let exam = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
        let s = propose(&Inputs {
            content: &c,
            progress: &p,
            history: &h,
            today,
            exams: vec![("1° appello".into(), exam)],
            minutes: [60; 7],
            sim_days: 3,
            variant: 0,
        });
        // dal 1 al 9: 6 giorni di studio e 3 di simulazione
        assert_eq!(s.days.len(), 9);
        assert!(s.day(NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()).unwrap().sim);
        assert!(s.day(NaiveDate::from_ymd_opt(2026, 12, 9).unwrap()).unwrap().sim);
        assert!(!s.day(today).unwrap().sim);
        // ogni argomento compare, al più 2 per materia al giorno, nessuno due giorni di fila all'inizio
        for t in ["chi-u1-t1", "chi-u1-t2", "bio-u1-t1"] {
            assert!(s.days.values().any(|d| d.topics.iter().any(|i| i.topic == t)), "{t}");
        }
        for d in s.days.values() {
            let chi = d.topics.iter().filter(|i| i.topic.starts_with("chi")).count();
            assert!(chi <= PER_SUBJECT);
            assert!(d.topics.iter().all(|i| i.questions <= CHUNK));
        }
        assert!(s.title.contains("simulazioni"));
        assert!(s.milestones.iter().any(|m| m.kind == "sims"));
        // il giorno dell'appello non è nel piano
        assert!(s.day(exam).is_none());
    }

    #[test]
    fn latest_ignores_future_and_sanitizes_unknown_topics() {
        let c = content();
        let dir = std::env::temp_dir().join(format!("prep-schedule-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let st = crate::store::Store::open(&dir).unwrap();
        let now = Utc::now();
        let mk = |at: DateTime<Utc>, by: &str, topic: &str| {
            let mut days = BTreeMap::new();
            days.insert(
                "2026-12-02".to_string(),
                PlanDay {
                    topics: vec![PlanItem { topic: topic.into(), questions: 20, why: String::new() }],
                    ..Default::default()
                },
            );
            Schedule {
                schema: 1,
                updated_at: at,
                by: by.into(),
                title: String::new(),
                why: String::new(),
                week_minutes: [0; 7],
                plan_minutes: [0; 7],
                sim_days: 3,
                auto: true,
                rolled_until: String::new(),
                days,
                milestones: vec![],
            }
        };
        let w = |name: &str, s: &Schedule| {
            st.write_mirror(&format!("{PLAN_DIR}/{name}.json"), serde_json::to_string(s).unwrap().as_bytes()).unwrap();
        };
        w("a", &mk(now - Duration::hours(1), "app", "chi-u1-t1"));
        w("b", &mk(now - Duration::minutes(10), "Claude (chat)", "nessuno"));
        w("c", &mk(now + Duration::days(30), "Claude (chat)", "bio-u1-t1"));
        let l = Schedule::latest(&st, &c, now).unwrap();
        assert_eq!(l.by, "Claude (chat)");
        // argomento sconosciuto tolto, il piano resta
        assert!(l.days["2026-12-02"].topics.is_empty());
        // una nuova versione vince sempre sull'ultima, anche con l'orologio indietro
        let mut mine = mk(now - Duration::days(1), "", "chi-u1-t2");
        mine.record(&st, &c, "app").unwrap();
        assert!(mine.updated_at > now - Duration::minutes(10));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn restart_after_a_week_off_fits_each_day_and_keeps_sim_and_rest_days() {
        // 15 argomenti (3 materie, crediti diversi), 8 domande l'uno: un piano di un mese
        let mut subjects = Vec::new();
        let mut qs = Vec::new();
        for (si, sub) in ["chi", "bio", "fis"].iter().enumerate() {
            let topics: Vec<String> =
                (1..=5).map(|t| format!(r#"{{"id":"{sub}-u1-t{t}","name":"Argomento {sub} {t}"}}"#)).collect();
            subjects.push(format!(
                r#"{{"id":"{sub}","name":"{sub}","units":[{{"id":"{sub}-u1","n":1,"name":"U1","cfu":{},"topics":[{}]}}]}}"#,
                si + 1,
                topics.join(",")
            ));
            for t in 1..=5 {
                for i in 0..8 {
                    qs.push(format!(
                        r#"{{"id":"{sub}-u1-t{t}-q{i}","topic":"{sub}-u1-t{t}","type":"fill","text":"Domanda numero {i}","answers":["x"],"explanation":"e"}}"#
                    ));
                }
            }
        }
        let syl = format!(
            r#"{{"schema":1,"title":"T","exam":{{"questions":3,"mcq":2,"fill":1,"options":5,"minutes":10,"correct":1,"wrong":0,"omitted":0,"pass":1}},"subjects":[{}]}}"#,
            subjects.join(",")
        );
        let q = format!(r#"{{"schema":1,"questions":[{}]}}"#, qs.join(","));
        let c =
            Content::from_files([("content/syllabus.json", syl.as_str()), ("content/questions/q.json", q.as_str())]);
        let h = History::default();
        let p = crate::progress::compute(&c, &h, None);
        let d = |m: u32, g: u32| NaiveDate::from_ymd_opt(2026, m, g).unwrap();
        let exam = d(1, 1).with_year(2027).unwrap();
        let inp = |today| Inputs {
            content: &c,
            progress: &p,
            history: &h,
            today,
            exams: vec![("1° appello".into(), exam)],
            minutes: [60; 7],
            sim_days: 3,
            variant: 0,
        };
        let mut old = propose(&inp(d(12, 1)));
        assert!(old.days.len() >= 30);
        // scelti a mano: un giorno di riposo e uno di simulazione in più
        old.days.insert(day_key(d(12, 15)), PlanDay { rest: true, ..Default::default() });
        old.days.insert(day_key(d(12, 20)), PlanDay { sim: true, review: 5, ..Default::default() });
        // fermo dal 1 al 7: 7 giorni saltati
        let today = d(12, 8);
        assert_eq!(old.missed_days(&c, &h, today), 7);
        let (s, rep) = old.restart(&inp(today));
        assert_eq!(s.by, "app (ripartenza)");
        assert_eq!(s.week_minutes, [60; 7]);
        // nessun giorno da oggi supera i minuti del giorno (200 s a domanda senza storico)
        for (k, day) in s.days.iter().filter(|(k, _)| parse_day(k).is_some_and(|x| x >= today)) {
            let wd = parse_day(k).unwrap().weekday().num_days_from_monday() as usize;
            let cap = minutes_to_questions(s.plan_minutes[wd], 200.0);
            let used = day.topics.iter().map(|i| i.questions).sum::<u32>() + day.review;
            assert!(used <= cap, "{k}: {used} su {cap}");
        }
        // giorni di riposo e di simulazione restano tali, anche quelli scelti a mano
        assert!(s.day(d(12, 15)).unwrap().rest && s.day(d(12, 15)).unwrap().topics.is_empty());
        assert!(s.day(d(12, 20)).unwrap().sim && s.day(d(12, 20)).unwrap().topics.is_empty());
        for k in 1..=3 {
            assert!(s.day(exam - Duration::days(k)).unwrap().sim);
        }
        // i giorni passati come erano
        assert_eq!(s.day(d(12, 3)), old.day(d(12, 3)));
        // tutto il previsto è o nel piano o tagliato
        assert!(rep.moved > 0);
        // «Sposta e basta»: come prima, con il conto
        let missed: u32 = (1..=7).map(|g| old.planned(d(12, g)) - old.day(d(12, g)).unwrap().review).sum();
        let mut moved = old.clone();
        let r = moved.roll_missed_report(&c, &h, today, &on_week([60; 7]), 200.0);
        // piano già pieno: quasi niente trova posto (è il caso per cui serve «Ricalibra»)
        assert_eq!(r.moved + r.cut, missed);
        assert!(r.cut > 0);
        assert_eq!(moved.missed_days(&c, &h, today), 0);
    }

    #[test]
    fn missed_days_move_forward_without_touching_planned_items() {
        let c = content();
        let h = History::default();
        let today = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let mut s = Schedule {
            schema: 1,
            updated_at: Utc::now(),
            by: "Claude (chat)".into(),
            title: String::new(),
            why: String::new(),
            week_minutes: [0; 7],
            plan_minutes: [0; 7],
            sim_days: 3,
            auto: true,
            rolled_until: "2026-11-30".into(),
            days: BTreeMap::new(),
            milestones: vec![],
        };
        s.days.insert(
            "2026-12-02".into(),
            PlanDay {
                topics: vec![PlanItem { topic: "chi-u1-t1".into(), questions: 20, why: "x".into() }],
                ..Default::default()
            },
        );
        s.days.insert(
            "2026-12-03".into(),
            PlanDay {
                topics: vec![PlanItem { topic: "bio-u1-t1".into(), questions: 10, why: String::new() }],
                ..Default::default()
            },
        );
        s.days.insert("2026-12-04".into(), PlanDay::default());
        assert!(s.roll_missed(&c, &h, today, &on_week([60; 7]), 60.0));
        let d3 = &s.days["2026-12-03"];
        assert!(d3.topics.iter().any(|i| i.topic == "bio-u1-t1" && i.questions == 10));
        assert!(d3.topics.iter().any(|i| i.topic == "chi-u1-t1" && i.questions == 20));
        assert_eq!(s.rolled_until, "2026-12-02");
        // una seconda volta non sposta di nuovo
        assert!(!s.roll_missed(&c, &h, today, &on_week([60; 7]), 60.0));
    }

    #[test]
    fn roll_missed_respects_chunk_per_day() {
        let c = content();
        let today = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let mut s = Schedule {
            schema: 1,
            updated_at: Utc::now(),
            by: "test".into(),
            title: String::new(),
            why: String::new(),
            week_minutes: [0; 7],
            plan_minutes: [0; 7],
            sim_days: 3,
            auto: true,
            rolled_until: "2026-11-30".into(),
            days: BTreeMap::new(),
            milestones: vec![],
        };
        s.days.insert(
            "2026-12-02".into(),
            PlanDay {
                topics: vec![
                    PlanItem { topic: "chi-u1-t1".into(), questions: 40, why: String::new() },
                    PlanItem { topic: "bio-u1-t1".into(), questions: 15, why: String::new() },
                ],
                ..Default::default()
            },
        );
        s.days.insert("2026-12-03".into(), PlanDay::default());
        s.days.insert("2026-12-04".into(), PlanDay::default());
        let rep = s.roll_missed_report(&c, &History::default(), today, &on_week([50; 7]), 60.0);
        assert_eq!(rep.moved, 55);
        assert_eq!(rep.cut, 0);
        assert!(s.days["2026-12-03"].topics.iter().any(|i| i.topic == "chi-u1-t1" && i.questions == CHUNK));
        assert!(s.days["2026-12-03"].topics.iter().any(|i| i.topic == "bio-u1-t1" && i.questions == 15));
        assert!(s.days["2026-12-04"].topics.iter().any(|i| i.topic == "chi-u1-t1" && i.questions == 10));
    }
}
