//! Sessioni di studio: è ciò che l'app committa in `progress/sessions/`.
//! Ogni sessione è un file nuovo e immutabile → nessun conflitto tra commit.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionKind {
    /// allenamento per unità/materia con correzione immediata
    Practice,
    /// simulazione d'esame (31 quesiti, 50 minuti)
    Exam,
    /// ripasso delle domande insicure/sbagliate
    Review,
    /// ripasso flashcard
    Flashcards,
    /// solo cambi di segnalazione "insicura" fatti fuori da un quiz
    Flags,
    /// ripetizione subito dopo un allenamento o un ripasso delle sole domande sbagliate: conta
    /// solo come tempo di studio, non per padronanza, ripasso, insicure o errori (le risposte
    /// appena viste non dicono quanto si sa). Le versioni dell'app di prima la ignorano.
    Drill,
    /// mazzo «Termini da fissare»: completamenti sbagliati di recente ripassati come carte
    /// (item `kind: "term"`, id della domanda, `grade` 0 non lo so, 1 quasi, 2 lo so). Conta solo
    /// come tempo di studio; due «Lo so» tolgono la carta dal mazzo (vedi [`crate::terms`]). Le
    /// versioni dell'app di prima la ignorano.
    Terms,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    /// id domanda o flashcard
    pub id: String,
    pub topic: String,
    /// "q" domanda, "card" flashcard
    pub kind: String,
    /// risposta data ("B", testo digitato) — None = omessa
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correct: Option<bool>,
    /// segnalata come "insicura" durante la risposta
    #[serde(default)]
    pub unsure: bool,
    /// voto flashcard: 0 di nuovo, 1 difficile, 2 bene, 3 facile
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<u8>,
    /// per le sessioni `flags`: true = segnala, false = rimuovi segnalazione
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flag: Option<bool>,
    /// secondi fino alla risposta (prima della versione con `read_secs` c'era anche la lettura
    /// della spiegazione)
    #[serde(default)]
    pub secs: u32,
    /// secondi passati sulla domanda dopo la conferma, a leggere la correzione (al massimo 300)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub read_secs: u32,
    /// perché è sbagliata, scelto da chi studia dopo l'errore (facoltativo): uno di [`WHY`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// completamento contestato dall'utente durante il quiz ("la mia risposta era giusta")
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contested: bool,
    /// flashcard: spiegazione scritta a parole prima di girare la carta
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// «Non lo so»: spiegazione aperta senza rispondere (`given` assente, `correct` false). Nel
    /// punteggio è omessa; per la ripetizione conta come un errore; nel report è a parte
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dontknow: bool,
    /// completamento scritto con un refuso di una lettera, segnalato dall'app e riscritto giusto
    /// (allenamento e ripasso): conta come giusta
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typo: bool,
    /// domanda messa a mano nel mazzo «Termini da fissare» («Aggiungi ai termini» dopo la
    /// risposta, allenamento e ripasso)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub term: bool,
    /// dopo un errore si è passati oltre prima della fine dell'attesa per leggere la spiegazione,
    /// senza tornarci a leggerla (allenamento e ripasso)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skip_read: bool,
}

/// Tipi di errore di `Item::why`, con il nome mostrato: distrazione, lacuna (non lo sapevo),
/// errore di calcolo, domanda a tranello.
pub const WHY: [(&str, &str); 4] = [
    ("distrazione", "Distrazione"),
    ("lacuna", "Non lo sapevo"),
    ("calcolo", "Errore di calcolo"),
    ("tranello", "Domanda a tranello"),
];

/// Conteggio dei tipi di errore di `items`, nell'ordine di [`WHY`].
pub fn why_counts<'a>(items: impl IntoIterator<Item = &'a Item>) -> [u32; 4] {
    let mut out = [0; 4];
    for it in items {
        if let Some(k) = it.why.as_deref().and_then(|w| WHY.iter().position(|(id, _)| *id == w)) {
            out[k] += 1;
        }
    }
    out
}

fn is_zero(x: &u32) -> bool {
    *x == 0
}

impl Item {
    /// Domanda non saputa: «Non lo so», oppure (sessioni di prima del pulsante) un completamento
    /// sbagliato con una risposta di uno o due caratteri, scritta solo per vedere la spiegazione.
    /// `fill` = la domanda è un completamento (le crocette si registrano con una lettera sola).
    pub fn dont_know(&self, fill: bool) -> bool {
        self.dontknow
            || (fill
                && self.correct == Some(false)
                && self.given.as_deref().is_some_and(|g| (1..=2).contains(&g.trim().chars().count())))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Score {
    pub correct: u32,
    pub wrong: u32,
    pub omitted: u32,
    pub unsure: u32,
    pub points: f64,
    pub max: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passed: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub schema: u32,
    pub id: String,
    pub kind: SessionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub device: String,
    pub items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<Score>,
    /// simulazioni: peso delle unità usato per ogni materia (vedi [`crate::simweights`])
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub weights: std::collections::BTreeMap<String, crate::simweights::Weights>,
    /// simulazioni con più materie: punteggio di ciascuna, con la soglia applicata a ciascuna
    /// (le materie non si sommano). `score` resta il totale delle risposte; il suo `passed` è
    /// vero solo se tutte le materie passano. Vedi [`Session::by_subject`].
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub scores: std::collections::BTreeMap<String, Score>,
    /// simulazioni: minuti dati per tutta la prova (0 = senza limite)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
}

/// Una materia di una simulazione: punteggio (con `passed` sulla soglia della materia) e
/// secondi usati sulle sue domande.
#[derive(Debug, Clone)]
pub struct SubjectScore {
    pub subject: String,
    pub score: Score,
    pub secs: u32,
}

impl Session {
    /// Simulazione: punteggio per materia, nell'ordine del programma. Si ricava sempre dalle
    /// risposte (vale anche per le sessioni di prima, che hanno solo il totale). Una sola voce
    /// se la prova è di una materia; vuoto se non è una simulazione.
    pub fn by_subject(&self, content: &crate::content::Content, rules: &crate::model::ExamRules) -> Vec<SubjectScore> {
        if self.kind != SessionKind::Exam {
            return Vec::new();
        }
        let of = |it: &Item| {
            content
                .subject_of_topic(&it.topic)
                .map(|s| s.id.clone())
                .or_else(|| self.subject.clone())
                .unwrap_or_default()
        };
        let mut order: Vec<String> = content.syllabus().subjects.iter().map(|s| s.id.clone()).collect();
        for it in &self.items {
            let s = of(it);
            if !order.contains(&s) {
                order.push(s);
            }
        }
        order
            .into_iter()
            .filter_map(|sid| {
                let items: Vec<Item> = self.items.iter().filter(|it| of(it) == sid).cloned().collect();
                if items.is_empty() {
                    return None;
                }
                let mut score = score_items(&items, rules.right(), rules.wrong, rules.omitted);
                score.passed = passes(score.points, rules.pass_for(items.len()));
                let secs = items.iter().map(|i| i.secs + i.read_secs).sum();
                Some(SubjectScore { subject: sid, score, secs })
            })
            .collect()
    }

    /// Simulazione superata: ogni materia sopra la soglia (con più materie), altrimenti il
    /// `passed` registrato.
    pub fn exam_passed(&self, content: &crate::content::Content, rules: &crate::model::ExamRules) -> Option<bool> {
        let v = self.by_subject(content, rules);
        if v.len() > 1 {
            all_passed(v.iter().map(|s| s.score.passed))
        } else {
            self.score.as_ref().and_then(|s| s.passed)
        }
    }

    /// Punteggio ricalcolato dalle risposte (fine prova, contestazioni): totale, materie e
    /// superamento. `keep_pass` tiene `passed` anche fuori dalle simulazioni (se c'era).
    pub fn rescore(&mut self, content: &crate::content::Content, rules: &crate::model::ExamRules, keep_pass: bool) {
        let mut sc = score_items(&self.items, rules.right(), rules.wrong, rules.omitted);
        let v = self.by_subject(content, rules);
        self.scores =
            if v.len() > 1 { v.into_iter().map(|s| (s.subject, s.score)).collect() } else { Default::default() };
        if self.kind == SessionKind::Exam {
            sc.passed = if self.scores.is_empty() {
                passes(sc.points, rules.pass_for(self.items.len()))
            } else {
                all_passed(self.scores.values().map(|s| s.passed))
            };
        } else if keep_pass {
            sc.passed = Some(sc.points >= rules.pass);
        }
        self.score = Some(sc);
    }

    /// Sessione di allenamento scritta prima del pulsante «Non lo so» (data o nessun item con
    /// `dontknow`): solo lì un completamento sbagliato di 1–2 caratteri vale come «Non lo so».
    /// Nelle simulazioni no: lì la spiegazione non si vede rispondendo.
    pub fn predates_dont_know(&self) -> bool {
        let since = DateTime::parse_from_rfc3339(DONTKNOW_SINCE).map(|d| d.with_timezone(&Utc));
        self.kind != SessionKind::Exam
            && since.is_ok_and(|d| self.started_at < d)
            && !self.items.iter().any(|i| i.dontknow)
    }

    pub fn new_id(kind: SessionKind, subject: Option<&str>, at: DateTime<Utc>) -> String {
        let k = match kind {
            SessionKind::Practice => "practice",
            SessionKind::Exam => "exam",
            SessionKind::Review => "review",
            SessionKind::Flashcards => "cards",
            SessionKind::Flags => "flags",
            SessionKind::Drill => "drill",
            SessionKind::Terms => "terms",
        };
        format!("{}-{}-{}-{:04x}", at.format("%Y%m%dT%H%M%SZ"), subject.unwrap_or("mix"), k, fastrand::u16(..))
    }

    /// percorso nel repository
    pub fn repo_path(&self) -> String {
        format!("progress/sessions/{}/{}.json", self.started_at.format("%Y-%m"), self.id)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serializzazione sessione") + "\n"
    }

    /// messaggio di commit leggibile
    pub fn commit_message(&self, subject_name: Option<&str>) -> String {
        let who = subject_name.unwrap_or("misto");
        match (&self.kind, &self.score) {
            // più materie: i punti di ciascuna, mai il totale
            (SessionKind::Exam, Some(s)) if !self.scores.is_empty() => format!(
                "simulazione {who}: {} ({})",
                self.scores
                    .iter()
                    .map(|(m, x)| format!("{m} {:.1}/{:.0}", x.points, x.max))
                    .collect::<Vec<_>>()
                    .join(", "),
                if s.passed == Some(true) { "superata" } else { "non superata" }
            ),
            (SessionKind::Exam, Some(s)) => format!(
                "simulazione {who}: {:.1}/{:.0} ({} ok, {} err, {} omesse, {} insicure)",
                s.points, s.max, s.correct, s.wrong, s.omitted, s.unsure
            ),
            (SessionKind::Practice | SessionKind::Review | SessionKind::Drill, Some(s)) => format!(
                "{} {who}: {}/{} corrette, {} insicure",
                match self.kind {
                    SessionKind::Review => "ripasso",
                    SessionKind::Drill => "ripetizione",
                    _ => "quiz",
                },
                s.correct,
                s.correct + s.wrong + s.omitted,
                s.unsure
            ),
            (SessionKind::Flashcards, _) => {
                let unsure = self.items.iter().filter(|i| i.unsure).count();
                format!("flashcard {who}: {} ripassate, {} insicure", self.items.len(), unsure)
            }
            (SessionKind::Terms, _) => {
                let known = self.items.iter().filter(|i| i.grade == Some(2)).count();
                format!("termini da fissare: {} ripassati, {known} saputi", self.items.len())
            }
            (SessionKind::Flags, _) => {
                let on = self.items.iter().filter(|i| i.flag == Some(true)).count();
                let off = self.items.iter().filter(|i| i.flag == Some(false)).count();
                format!("segnalazioni: +{on} insicure, -{off} risolte")
            }
            _ => format!("sessione {}", self.id),
        }
    }
}

/// Sopra la soglia (con un margine per gli arrotondamenti della soglia in proporzione); `None` se
/// l'esame non ha una soglia.
fn passes(points: f64, pass: Option<f64>) -> Option<bool> {
    pass.map(|p| points + 1e-9 >= p)
}

/// Tutte le materie superate; `None` se non c'è una soglia.
fn all_passed(v: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    v.into_iter().try_fold(true, |a, p| p.map(|p| a && p))
}

/// Calcola il punteggio con le regole d'esame (+1 / -0.1 / 0).
/// Da quando le sessioni hanno il campo `dontknow` (vedi [`Session::predates_dont_know`]).
pub const DONTKNOW_SINCE: &str = "2026-12-14T00:00:00Z";

pub fn score_items(items: &[Item], correct_pts: f64, wrong_pts: f64, omitted_pts: f64) -> Score {
    let mut s = Score::default();
    for it in items {
        match (it.given.as_ref(), it.correct) {
            (None, _) => s.omitted += 1,
            (Some(_), Some(true)) => s.correct += 1,
            _ => s.wrong += 1,
        }
        if it.unsure {
            s.unsure += 1;
        }
    }
    s.points = s.correct as f64 * correct_pts + s.wrong as f64 * wrong_pts + s.omitted as f64 * omitted_pts;
    s.max = items.len() as f64 * correct_pts;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn why_is_optional_and_counted_by_kind() {
        // sessioni di prima: niente `why`, si leggono come sempre
        let old: Item =
            serde_json::from_str(r#"{"id":"q1","topic":"t","kind":"q","given":"B","correct":false,"secs":12}"#)
                .unwrap();
        assert_eq!((old.why.as_deref(), old.read_secs), (None, 0));
        assert!(!serde_json::to_string(&old).unwrap().contains("why"));
        let mut a = old.clone();
        a.why = Some("lacuna".into());
        let j = serde_json::to_string(&a).unwrap();
        assert!(j.contains(r#""why":"lacuna""#), "{j}");
        let mut b = old.clone();
        b.why = Some("tranello".into());
        let mut c = old.clone();
        c.why = Some("sconosciuto".into());
        assert_eq!(why_counts([&a, &b, &old, &c, &a]), [0, 2, 0, 1]);
    }
}
