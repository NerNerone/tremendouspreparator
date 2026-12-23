//! Quello che l'app lascia pronto a chi mostra le notifiche quando è chiusa (il receiver Java su
//! Android, il processo `--promemoria` sul computer): la lista degli avvisi, già scritta (vedi
//! [`crate::recall`]), e il piano di oggi per la sua notifica fissa.

use crate::recall::Call;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "reminder.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GoalItem {
    pub name: String,
    pub done: u32,
    pub target: u32,
    /// id dell'argomento (vuoto nei file scritti da versioni precedenti)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub topic: String,
    /// colore della materia, ARGB (0 = quello dell'app), per la barra della notifica
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub color: u32,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Obiettivi confermati per un giorno, con l'avanzamento al momento della scrittura.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GoalsState {
    pub date: String,
    pub items: Vec<GoalItem>,
    /// argomenti da ripassare oggi (non contano per «completati»)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub review: Vec<GoalItem>,
}

/// Orari dei promemoria di una volta, per riconoscere chi li aveva cambiati.
pub const DEFAULT_TIMES: [&str; 4] = ["08:30", "13:45", "17:30", "21:00"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ReminderState {
    /// notifica fissa del piano di oggi
    pub enabled: bool,
    /// ultimo giorno di studio, "AAAA-MM-GG"
    #[serde(default)]
    pub last_study: String,
    /// da quest'ora la notifica del piano offre «Domani»
    #[serde(default = "d_eh")]
    pub evening_hour: u32,
    #[serde(default = "d_em")]
    pub evening_minute: u32,
    #[serde(default)]
    pub goals: Option<GoalsState>,
    /// avvisi in ordine; finita la lista, silenzio
    #[serde(default)]
    pub calls: Vec<Call>,
    /// quando si è usata ogni frase
    #[serde(default)]
    pub used: BTreeMap<String, String>,
    /// «Spegni» toccato su una notifica («richiamo», «data»): lo scrive Java, l'app lo passa
    /// nelle Impostazioni
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
}

/// 80 → "1 h 20′", 45 → "45′", 240 → "4 h".
pub fn hm_min(m: u32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m}′"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m}′"),
    }
}

fn d_eh() -> u32 {
    21
}
fn d_em() -> u32 {
    30
}

/// "18:30" → (18, 30)
pub fn parse_time(s: &str) -> Option<(u32, u32)> {
    let (h, m) = s.trim().split_once([':', '.'])?;
    let (h, m) = (h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

impl ReminderState {
    pub fn load(dir: &Path) -> Option<ReminderState> {
        serde_json::from_str(&crate::vfs::read_to_string(&dir.join(FILE)).ok()?).ok()
    }

    /// Scrive il file solo se è cambiato.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let j = serde_json::to_string_pretty(self)?;
        let p = dir.join(FILE);
        if crate::vfs::read_to_string(&p).ok().as_deref() == Some(j.as_str()) {
            return Ok(());
        }
        crate::vfs::write(&p, j.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obiettivi_scritti_da_versioni_precedenti() {
        // senza argomento, colore e ripasso: si leggono uguale, e si riscrivono senza
        let old = r#"{"date":"2026-11-10","items":[{"name":"pH","done":2,"target":10}]}"#;
        let g: GoalsState = serde_json::from_str(old).unwrap();
        assert_eq!(g.items[0], GoalItem { name: "pH".into(), done: 2, target: 10, ..Default::default() });
        assert!(g.review.is_empty());
        assert_eq!(serde_json::to_string(&g).unwrap(), old);
        let mut g = g;
        g.items[0].topic = "ph".into();
        g.items[0].color = 0xff9ecaff;
        let back: GoalsState = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        assert_eq!(back, g);
    }

    #[test]
    fn a_file_from_the_four_daily_reminders_has_no_calls() {
        let old = r#"{"enabled":true,"hour":18,"minute":30,"times":["08:30"],"slots":[{"date":"2026-12-23",
            "hour":8,"minute":30,"title":"Buongiorno!","text":""}],"studied_today":4}"#;
        let s: ReminderState = serde_json::from_str(old).unwrap();
        assert!(s.enabled && s.calls.is_empty() && s.off.is_empty());
    }

    #[test]
    fn times() {
        assert_eq!(parse_time(" 8.05 "), Some((8, 5)));
        assert_eq!(parse_time("24:00"), None);
    }
}
