//! Tempo passato a leggere i libri nel lettore dell'app, per giorno e per argomento.
//!
//! Resta sul dispositivo (file `letture.json` nella cartella dell'esame, fuori dai progressi
//! sincronizzati): serve alla barra «Oggi … su …» e a «teoria ✓» negli obiettivi. Si tengono
//! solo gli ultimi [`KEEP_DAYS`] giorni.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "letture.json";
pub const KEEP_DAYS: i64 = 35;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DayReading {
    /// secondi di lettura del giorno
    #[serde(default)]
    pub secs: u32,
    /// secondi per argomento del syllabus (una sezione con più argomenti conta per ognuno)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub topics: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadingLog {
    /// "AAAA-MM-GG" (ora locale) → lettura del giorno
    #[serde(default)]
    pub days: BTreeMap<String, DayReading>,
}

fn key(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

impl ReadingLog {
    pub fn load(dir: &Path) -> ReadingLog {
        crate::vfs::read_to_string(&dir.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let j = serde_json::to_string(self)?;
        crate::vfs::write(&dir.join(FILE), j.as_bytes())
    }

    /// Aggiunge `secs` di lettura a `day`, e a ognuno di `topics`.
    pub fn add(&mut self, day: NaiveDate, topics: &[String], secs: u32) {
        if secs == 0 {
            return;
        }
        let d = self.days.entry(key(day)).or_default();
        d.secs += secs;
        for t in topics {
            *d.topics.entry(t.clone()).or_default() += secs;
        }
    }

    /// Unisce le letture di `other` (quelle non ancora scritte su disco).
    pub fn merge(&mut self, other: &ReadingLog) {
        for (k, d) in &other.days {
            let e = self.days.entry(k.clone()).or_default();
            e.secs += d.secs;
            for (t, s) in &d.topics {
                *e.topics.entry(t.clone()).or_default() += s;
            }
        }
    }

    pub fn secs_on(&self, day: NaiveDate) -> u32 {
        self.days.get(&key(day)).map_or(0, |d| d.secs)
    }

    pub fn topic_secs(&self, day: NaiveDate, topic: &str) -> u32 {
        self.days.get(&key(day)).and_then(|d| d.topics.get(topic)).copied().unwrap_or(0)
    }

    /// Toglie i giorni più vecchi di [`KEEP_DAYS`].
    pub fn prune(&mut self, today: NaiveDate) {
        let oldest = key(today - chrono::Duration::days(KEEP_DAYS));
        self.days.retain(|k, _| *k >= oldest);
    }

    pub fn is_empty(&self) -> bool {
        self.days.values().all(|d| d.secs == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_adds_per_day_and_topic_merges_and_prunes() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let mut a = ReadingLog::default();
        a.add(d, &["t1".into(), "t2".into()], 90);
        a.add(d, &[], 30);
        let mut b = ReadingLog::default();
        b.add(d, &["t1".into()], 40);
        b.add(d - chrono::Duration::days(40), &["t1".into()], 100);
        a.merge(&b);
        assert_eq!(a.secs_on(d), 160);
        assert_eq!(a.topic_secs(d, "t1"), 130);
        assert_eq!(a.topic_secs(d, "t2"), 90);
        assert_eq!(a.topic_secs(d, "t3"), 0);
        a.prune(d);
        assert_eq!(a.days.len(), 1);
        let j = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<ReadingLog>(&j).unwrap(), a);
    }
}
