//! Peso delle unità nelle simulazioni: quante domande pesca ogni unità di una materia.
//!
//! Di base vale il peso del pacchetto (i `cfu` dell'unità, o `exam_weight` per tipo di domanda);
//! se il pacchetto non lo indica (campo assente o 0 in tutte le unità della materia) a ogni prova
//! si estrae un peso intero da [`RANDOM_MIN`] a [`RANDOM_MAX`], separatamente per crocette e
//! completamenti. Chi vuole lo regola a mano, con gli stessi pesi per i due tipi o con pesi
//! diversi; peso 0 esclude l'unità. La scelta vale solo per le simulazioni: piano e stima della
//! preparazione restano sui CFU del pacchetto.

use crate::model::{ExamRules, QKind, Subject};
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
    /// i pesi del pacchetto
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
    /// unità → peso delle crocette (e dei completamenti, se `fill` è vuoto): quelli scelti a
    /// mano (impostazioni) o quelli usati (registro)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub units: BTreeMap<String, f64>,
    /// unità → peso dei completamenti, se diverso da quello delle crocette
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fill: BTreeMap<String, f64>,
}

impl Weights {
    /// Pesi per le domande di tipo `kind`.
    pub fn for_kind(&self, kind: QKind) -> &BTreeMap<String, f64> {
        if kind == QKind::Fill && !self.fill.is_empty() {
            &self.fill
        } else {
            &self.units
        }
    }

    /// Pesi diversi per crocette e completamenti.
    pub fn split(&self) -> bool {
        !self.fill.is_empty()
    }
}

/// Il pacchetto indica il peso delle unità di questa materia?
pub fn package_has(sub: &Subject) -> bool {
    sub.units.iter().any(|u| u.pkg_weight(QKind::Mcq) > 0.0 || u.pkg_weight(QKind::Fill) > 0.0)
}

/// Il pacchetto dà pesi diversi ai due tipi di domanda?
pub fn package_split(sub: &Subject) -> bool {
    sub.units.iter().any(|u| u.pkg_weight(QKind::Mcq) != u.pkg_weight(QKind::Fill))
}

/// Pesi del pacchetto per un tipo di domanda.
pub fn package(sub: &Subject, kind: QKind) -> BTreeMap<String, f64> {
    sub.units.iter().map(|u| (u.id.clone(), u.pkg_weight(kind))).collect()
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

/// Pesi a mano di partenza per ogni unità e tipo: quelli salvati, poi quelli del pacchetto,
/// altrimenti 1.
pub fn manual(sub: &Subject, saved: &BTreeMap<String, f64>, kind: QKind) -> BTreeMap<String, f64> {
    let has = package_has(sub);
    sub.units
        .iter()
        .map(|u| {
            let w = saved.get(&u.id).copied().unwrap_or(if has { u.pkg_weight(kind) } else { 1.0 });
            (u.id.clone(), w.clamp(0.0, MAX_WEIGHT))
        })
        .collect()
}

/// «A mano» partendo da quello che dà il pacchetto (pesi diversi per tipo, se li ha).
pub fn manual_start(sub: &Subject) -> Weights {
    let empty = BTreeMap::new();
    let units = manual(sub, &empty, QKind::Mcq);
    let fill = if package_split(sub) { manual(sub, &empty, QKind::Fill) } else { BTreeMap::new() };
    Weights { mode: Mode::Mano, units, fill }
}

/// Pesi da usare in una prova (con «A caso» si estraggono adesso, per tipo).
pub fn resolve(sub: &Subject, w: &Weights) -> Weights {
    let w = current(sub, Some(w));
    let random = || -> BTreeMap<String, f64> {
        sub.units.iter().map(|u| (u.id.clone(), fastrand::u32(RANDOM_MIN..=RANDOM_MAX) as f64)).collect()
    };
    let (units, fill) = match w.mode {
        Mode::Pacchetto => {
            (package(sub, QKind::Mcq), if package_split(sub) { package(sub, QKind::Fill) } else { BTreeMap::new() })
        }
        Mode::Caso => (random(), random()),
        Mode::Mano => (
            manual(sub, &w.units, QKind::Mcq),
            if w.split() { manual(sub, &w.fill, QKind::Fill) } else { BTreeMap::new() },
        ),
    };
    Weights { mode: w.mode, units, fill }
}

/// Quante crocette e quanti completamenti avrà ogni unità (nell'ordine della materia), con pesi
/// `w` e regole `rules`: i due tipi si ripartiscono ciascuno per conto suo, come nella prova.
pub fn preview(sub: &Subject, w: &Weights, rules: &ExamRules) -> Vec<(usize, usize)> {
    let of = |kind: QKind| -> Vec<f64> {
        sub.units.iter().map(|u| w.for_kind(kind).get(&u.id).copied().unwrap_or(0.0)).collect()
    };
    let a = crate::select::apportion(&of(QKind::Mcq), rules.mcq);
    let b = crate::select::apportion(&of(QKind::Fill), rules.fill);
    a.into_iter().zip(b).collect()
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
                exam_weight: None,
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
        let p = preview(&s, &w, &rules());
        assert_eq!(p.iter().map(|(a, b)| a + b).sum::<usize>(), 31);
        assert!(p[0].0 > p[3].0 && p[0].1 > p[3].1);
        assert!(w.fill.is_empty(), "stessi pesi del pacchetto per i due tipi");

        let none = sub(&[0.0, 0.0, 0.0]);
        for _ in 0..50 {
            let w = resolve(&none, &Weights::default());
            assert_eq!(w.mode, Mode::Caso);
            assert_eq!(w.units.len(), 3);
            assert!(w.units.values().all(|x| (RANDOM_MIN as f64..=RANDOM_MAX as f64).contains(x)));
            assert_eq!(w.fill.len(), 3, "completamenti estratti a parte");
        }
    }

    #[test]
    fn manual_starts_from_package_or_one_and_zero_excludes() {
        let s = sub(&[3.0, 2.0]);
        let m = manual(&s, &BTreeMap::from([("chi-u2".to_string(), 0.0)]), QKind::Mcq);
        assert_eq!(m["chi-u1"], 3.0);
        assert_eq!(m["chi-u2"], 0.0);
        let w = Weights { mode: Mode::Mano, units: m, fill: BTreeMap::new() };
        assert_eq!(preview(&s, &w, &rules()), vec![(21, 10), (0, 0)]);
        let none = sub(&[0.0, 0.0]);
        assert!(manual(&none, &BTreeMap::new(), QKind::Fill).values().all(|x| *x == 1.0));
        let w = resolve(
            &none,
            &Weights { mode: Mode::Mano, units: BTreeMap::from([("chi-u1".into(), 20.0)]), fill: BTreeMap::new() },
        );
        assert_eq!(w.units["chi-u1"], MAX_WEIGHT);
    }

    #[test]
    fn package_and_manual_weights_per_question_kind() {
        let mut s = sub(&[1.0, 1.0]);
        s.units[0].exam_weight = Some(crate::model::KindWeight { mcq: None, fill: Some(3.0) });
        assert!(package_split(&s));
        let w = resolve(&s, &Weights::default());
        assert_eq!((w.units["chi-u1"], w.fill["chi-u1"]), (1.0, 3.0));
        let p = preview(&s, &w, &rules());
        assert_eq!(p, vec![(11, 8), (10, 2)]);
        let m = manual_start(&s);
        assert_eq!((m.units["chi-u1"], m.fill["chi-u1"]), (1.0, 3.0));
        // a mano con i completamenti a parte
        let x = Weights {
            mode: Mode::Mano,
            units: BTreeMap::from([("chi-u1".into(), 2.0)]),
            fill: BTreeMap::from([("chi-u2".into(), 0.0)]),
        };
        let r = resolve(&s, &x);
        assert_eq!((r.units["chi-u1"], r.units["chi-u2"]), (2.0, 1.0));
        assert_eq!((r.fill["chi-u1"], r.fill["chi-u2"]), (3.0, 0.0));
        assert_eq!(preview(&s, &r, &rules()), vec![(14, 10), (7, 0)]);
    }

    #[test]
    fn json_is_small_and_old_files_still_read() {
        let w = Weights { mode: Mode::Caso, units: BTreeMap::new(), fill: BTreeMap::new() };
        assert_eq!(serde_json::to_string(&w).unwrap(), r#"{"mode":"caso"}"#);
        let r: Weights = serde_json::from_str(r#"{"mode":"mano","units":{"chi-u1":2}}"#).unwrap();
        assert_eq!(r.units["chi-u1"], 2.0);
        assert!(!r.split());
    }
}
