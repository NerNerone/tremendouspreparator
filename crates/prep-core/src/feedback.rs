//! Feedback scritto dall'app (`progress/feedback/AAAA-MM/<id>.json`, immutabile)
//! e risposte di Claude (`progress/feedback_status.json`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Feedback {
    pub schema: u32,
    pub id: String,
    pub created_at: DateTime<Utc>,
    /// "session" (fine quiz/simulazione), "general" (scheda Feedback), "question" (segnalazione su una domanda),
    /// "contest" (completamento contestato: `item` + `given`, vedi `contest.rs`)
    pub kind: String,
    /// contenuti | domanda | app | altro
    #[serde(default)]
    pub category: String,
    /// sessione a cui si riferisce
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// es. "simulazione Fisica: 19,4/31" — contesto leggibile
    #[serde(default)]
    pub context: String,
    /// domanda/flashcard segnalata
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// "contest": la risposta data che l'utente chiede di accettare
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given: Option<String>,
    /// gradimento 1..5
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<u8>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub app_version: String,
}

impl Feedback {
    pub fn new_id(at: DateTime<Utc>) -> String {
        format!("{}-fb-{:04x}", at.format("%Y%m%dT%H%M%SZ"), fastrand::u16(..))
    }

    pub fn repo_path(&self) -> String {
        format!("progress/feedback/{}/{}.json", self.created_at.format("%Y-%m"), self.id)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serializzazione feedback") + "\n"
    }

    pub fn commit_message(&self) -> String {
        let stars = self.rating.map(|r| format!(" {r}/5")).unwrap_or_default();
        let head: String = self.text.chars().take(60).collect();
        let tail = if self.text.chars().count() > 60 { "…" } else { "" };
        format!("feedback {}{stars}: {head}{tail}", if self.category.is_empty() { &self.kind } else { &self.category })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackReply {
    /// letto | in lavorazione | integrato | non applicabile
    pub status: String,
    #[serde(default)]
    pub reply: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FeedbackStatus {
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub items: BTreeMap<String, FeedbackReply>,
}

/// Stati previsti per le risposte in `progress/feedback_status.json` (più «respinto» per le
/// contestazioni, vedi `contest::rejected`).
pub const STATUSES: [&str; 4] = ["letto", "in lavorazione", "integrato", "non applicabile"];

/// Controlli di `prep validate` su `progress/feedback_status.json`, che scrive un'AI: formato,
/// risposte a feedback che esistono e stati previsti. Un file illeggibile l'app lo ignora tutto
/// (anche le contestazioni respinte tornerebbero accettate).
pub fn check_status(txt: &str, ids: &std::collections::HashSet<String>) -> Vec<String> {
    const F: &str = "progress/feedback_status.json";
    let st: FeedbackStatus = match serde_json::from_str(txt) {
        Ok(s) => s,
        Err(e) => return vec![format!("{F}: formato non valido ({e})")],
    };
    let mut w = Vec::new();
    for (id, r) in &st.items {
        if !ids.contains(id) {
            w.push(format!("{F}: risposta a un feedback che non c'è '{id}'"));
        }
        let s = r.status.trim().to_lowercase();
        if !STATUSES.contains(&s.as_str()) && !crate::contest::rejected(&s) {
            w.push(format!("{F}: {id}: stato '{}' non previsto ({})", r.status, STATUSES.join(", ")));
        }
    }
    w
}

#[cfg(test)]
mod check_tests {
    use super::*;

    #[test]
    fn risposte_ai_feedback_controllate() {
        let ids: std::collections::HashSet<String> = ["a".to_string(), "b".to_string()].into();
        let ok = r#"{"schema":1,"items":{"a":{"status":"integrato","reply":"fatto"},"b":{"status":"Respinto"}}}"#;
        assert!(check_status(ok, &ids).is_empty());
        let bad = r#"{"schema":1,"items":{"a":{"status":"fatto"},"zz":{"status":"letto"}}}"#;
        let w = check_status(bad, &ids);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w.iter().any(|x| x.contains("'fatto'")) && w.iter().any(|x| x.contains("'zz'")));
        assert!(check_status("\"x\"", &ids)[0].contains("formato non valido"));
    }
}
