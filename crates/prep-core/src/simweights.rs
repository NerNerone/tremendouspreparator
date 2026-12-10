//! Peso delle unità nelle simulazioni: quante domande pesca ogni unità di una materia.
//!
//! Di base vale il peso del pacchetto (i `cfu` dell'unità); se il pacchetto non lo indica (campo
//! assente o 0 in tutte le unità della materia) a ogni prova si estrae un peso intero da
//! [`RANDOM_MIN`] a [`RANDOM_MAX`]. Chi vuole lo regola a mano; peso 0 esclude l'unità. La scelta
//! vale solo per le simulazioni: piano e stima della preparazione restano sui CFU del pacchetto.

use crate::model::{ExamRules, Subject};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Peso estratto a caso: intero tra questi due estremi (compresi).
pub const RANDOM_MIN: u32 = 1;
pub const RANDOM_MAX: u32 = 3;
/// Peso massimo che si può dare a mano.
pub const MAX_WEIGHT: f64 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// i `cfu` del pacchetto
    #[default]
    Pacchetto,
    /// estratti a ogni prova
    Caso,
    /// scelti da chi studia
    Mano,
}

/// Scelta per una materia (impostazioni) o pesi usati in una prova (registro).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Weights {
    pub mode: Mode,
    /// unità → peso: quelli scelti a mano (impostazioni) o quelli usati (registro)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub units: BTreeMap<String, f64>,
}

/// Il pacchetto indica il peso delle unità di questa materia?
pub fn package_has(sub: &Subject) -> bool {
    sub.units.iter().any(|u| u.cfu > 0.0)
}

/// Scelta in vigore: quella salvata o quella di base. «Dal pacchetto» con un pacchetto senza
/// pesi vale «A caso».
pub fn current(sub: &Subject, saved: Option<&Weights>) -> Weights {
    let mut w = saved.cloned().unwrap_or_default();
    if w.mode == Mode::Pacchetto && !package_has(sub) {
        w.mode = Mode::Caso;
    }
    w
}

/// Pesi a mano di partenza per ogni unità: quelli salvati, poi i CFU del pacchetto, altrimenti 1.
pub fn manual(sub: &Subject, saved: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let has = package_has(sub);
    sub.units
        .iter()
        .map(|u| {
            let w = saved.get(&u.id).copied().unwrap_or(if has { u.cfu } else { 1.0 });
            (u.id.clone(), w.clamp(0.0, MAX_WEIGHT))
        })
        .collect()
}

/// Pesi da usare in una prova (con «A caso» si estraggono adesso).
pub fn resolve(sub: &Subject, w: &Weights) -> Weights {
    let w = current(sub, Some(w));
    let units = match w.mode {
        Mode::Pacchetto => sub.units.iter().map(|u| (u.id.clone(), u.cfu.max(0.0))).collect(),
        Mode::Caso => sub.units.iter().map(|u| (u.id.clone(), fastrand::u32(RANDOM_MIN..=RANDOM_MAX) as f64)).collect(),
        Mode::Mano => manual(sub, &w.units),
    };
    Weights { mode: w.mode, units }
}

/// Quante domande avrà ogni unità (nell'ordine della materia), con pesi `w` e regole `rules`:
/// risposta multipla e completamento si ripartiscono ciascuna per conto suo, come nella prova.
pub fn preview(sub: &Subject, w: &BTreeMap<String, f64>, rules: &ExamRules) -> Vec<usize> {
    let weights: Vec<f64> = sub.units.iter().map(|u| w.get(&u.id).copied().unwrap_or(0.0)).collect();
    let a = crate::select::apportion(&weights, rules.mcq);
    let b = crate::select::apportion(&weights, rules.fill);
    a.into_iter().zip(b).map(|(x, y)| x + y).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Topic, Unit};

    fn sub(cfu: &[f64]) -> Subject {
        let units = cfu
            .iter()
            .enumerate()
            .map(|(i, c)| Unit {
                id: format!("chi-u{}", i + 1),
                n: i as u32 + 1,
                name: format!("U{}", i + 1),
                cfu: *c,
                topics: vec![Topic { id: format!("chi-u{}-t1", i + 1), name: "T".into() }],
            })
            .collect();
        serde_json::from_value::<Subject>(serde_json::json!({"id": "chi", "name": "Chimica", "units": []}))
            .map(|mut s| {
                s.units = units;
                s
            })
            .unwrap()
    }

    fn rules() -> ExamRules {
        serde_json::from_value(serde_json::json!({"questions": 31, "mcq": 21, "fill": 10, "options": 5,
            "minutes": 100, "correct": 1.0, "wrong": -0.25, "omitted": 0.0, "pass": 18.0}))
        .unwrap()
    }

    #[test]
    fn package_weights_by_default_random_when_package_has_none() {
        let s = sub(&[3.0, 2.0, 2.0, 1.0]);
        let w = resolve(&s, &Weights::default());
        assert_eq!(w.mode, Mode::Pacchetto);
        assert_eq!(w.units["chi-u1"], 3.0);
        let p = preview(&s, &w.units, &rules());
        assert_eq!(p.iter().sum::<usize>(), 31);
        assert!(p[0] > p[3]);

        let none = sub(&[0.0, 0.0, 0.0]);
        for _ in 0..50 {
            let w = resolve(&none, &Weights::default());
            assert_eq!(w.mode, Mode::Caso);
            assert_eq!(w.units.len(), 3);
            assert!(w.units.values().all(|x| (RANDOM_MIN as f64..=RANDOM_MAX as f64).contains(x)));
        }
    }

    #[test]
    fn manual_starts_from_package_or_one_and_zero_excludes() {
        let s = sub(&[3.0, 2.0]);
        let m = manual(&s, &BTreeMap::from([("chi-u2".to_string(), 0.0)]));
        assert_eq!(m["chi-u1"], 3.0);
        assert_eq!(m["chi-u2"], 0.0);
        let p = preview(&s, &m, &rules());
        assert_eq!(p, vec![31, 0]);
        let none = sub(&[0.0, 0.0]);
        assert!(manual(&none, &BTreeMap::new()).values().all(|x| *x == 1.0));
        let w = resolve(&none, &Weights { mode: Mode::Mano, units: BTreeMap::from([("chi-u1".into(), 20.0)]) });
        assert_eq!(w.units["chi-u1"], MAX_WEIGHT);
    }

    #[test]
    fn json_is_small_and_old_files_still_read() {
        let w = Weights { mode: Mode::Caso, units: BTreeMap::new() };
        assert_eq!(serde_json::to_string(&w).unwrap(), r#"{"mode":"caso"}"#);
        let r: Weights = serde_json::from_str(r#"{"mode":"mano","units":{"chi-u1":2}}"#).unwrap();
        assert_eq!(r.units["chi-u1"], 2.0);
    }
}
