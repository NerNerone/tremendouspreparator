//! Domande e tempo di una simulazione: di base quelli del pacchetto ([`ExamRules`]); chi studia
//! può scegliere a mano quante domande a risposta multipla, quante da completare e quanti minuti,
//! per materia. La scelta vale solo per le simulazioni: piano e stima restano sull'esame vero.

use crate::model::ExamRules;
use serde::{Deserialize, Serialize};

/// Al massimo, a materia.
pub const MAX_QUESTIONS: usize = 200;
pub const MAX_MINUTES: u32 = 600;

/// Prova scelta a mano, per ogni materia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shape {
    pub mcq: usize,
    pub fill: usize,
    pub minutes: u32,
}

impl Shape {
    /// Quella del pacchetto; se non dice niente, 20 a risposta multipla in 30 minuti.
    pub fn package(r: &ExamRules) -> Shape {
        let (mcq, fill) = match (r.mcq, r.fill, r.questions) {
            (0, 0, 0) => (20, 0),
            // solo il totale: tutte a risposta multipla
            (0, 0, n) => (n, 0),
            (m, f, _) => (m, f),
        };
        let minutes = if r.minutes > 0 { r.minutes } else { (mcq + fill) as u32 * 3 / 2 };
        Shape { mcq, fill, minutes }.valid()
    }

    /// Dentro i limiti e con almeno una domanda.
    pub fn valid(self) -> Shape {
        let fill = self.fill.min(MAX_QUESTIONS);
        let mcq = self.mcq.clamp(usize::from(fill == 0), MAX_QUESTIONS);
        Shape { mcq, fill, minutes: self.minutes.clamp(1, MAX_MINUTES) }
    }

    pub fn questions(&self) -> usize {
        self.mcq + self.fill
    }
}

/// Le regole con cui si estrae e si cronometra la prova: punti, soglia e date del pacchetto,
/// domande e minuti scelti (o del pacchetto).
pub fn rules(package: &ExamRules, chosen: Option<Shape>) -> ExamRules {
    let s = chosen.map(Shape::valid).unwrap_or_else(|| Shape::package(package));
    ExamRules { questions: s.questions(), mcq: s.mcq, fill: s.fill, minutes: s.minutes, ..package.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exam() -> ExamRules {
        ExamRules {
            questions: 31,
            mcq: 21,
            fill: 10,
            minutes: 45,
            correct: 1.0,
            wrong: -0.1,
            pass: 18.0,
            ..Default::default()
        }
    }

    #[test]
    fn package_unless_chosen_by_hand() {
        let r = rules(&exam(), None);
        assert_eq!((r.questions, r.mcq, r.fill, r.minutes), (31, 21, 10, 45));
        let r = rules(&exam(), Some(Shape { mcq: 0, fill: 12, minutes: 15 }));
        assert_eq!((r.questions, r.mcq, r.fill, r.minutes), (12, 0, 12, 15));
        // punti e soglia restano quelli dell'esame
        assert_eq!((r.wrong, r.pass), (-0.1, 18.0));
    }

    #[test]
    fn package_without_rules_and_limits() {
        assert_eq!(Shape::package(&ExamRules::default()), Shape { mcq: 20, fill: 0, minutes: 30 });
        let only_total = ExamRules { questions: 40, minutes: 60, ..Default::default() };
        assert_eq!(Shape::package(&only_total), Shape { mcq: 40, fill: 0, minutes: 60 });
        // mai zero domande né zero minuti, mai oltre i limiti
        assert_eq!(Shape { mcq: 0, fill: 0, minutes: 0 }.valid(), Shape { mcq: 1, fill: 0, minutes: 1 });
        let big = Shape { mcq: 9999, fill: 9999, minutes: 9999 }.valid();
        assert_eq!((big.mcq, big.fill, big.minutes), (MAX_QUESTIONS, MAX_QUESTIONS, MAX_MINUTES));
    }

    #[test]
    fn pass_mark_follows_the_number_of_questions() {
        let e = exam();
        assert_eq!(e.pass_for(31), Some(18.0));
        assert!((e.pass_for(62).unwrap() - 36.0).abs() < 1e-9);
        assert!((e.pass_for(10).unwrap() - 180.0 / 31.0).abs() < 1e-9);
        assert_eq!(ExamRules::default().pass_for(10), None);
        // senza numero di domande nel pacchetto la soglia resta quella scritta
        assert_eq!(ExamRules { pass: 6.0, ..Default::default() }.pass_for(10), Some(6.0));
    }
}
