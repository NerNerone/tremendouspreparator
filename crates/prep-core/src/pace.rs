//! Ritmo delle risposte in allenamento e ripasso: quando una risposta è «di fretta», quando
//! avvisare chi sta correndo troppo e quanto aspettare dopo un errore prima di «Avanti».
//! Mai in simulazione: lì decide il tempo d'esame.

use crate::model::{QKind, Question};
use std::collections::VecDeque;

/// Ultime risposte guardate per il banner.
pub const WINDOW: usize = 5;
/// Errori di fretta, nella finestra, che fanno comparire il banner.
pub const RUSHED_WRONG: usize = 3;
/// Il banner torna al più una volta ogni tante risposte.
pub const COOLDOWN: usize = 10;

/// Secondi sotto i quali una risposta è di fretta: almeno 12 s, 0,06 s per carattere di testo
/// e opzioni; per le domande di calcolo almeno 25 s.
pub fn threshold(q: &Question) -> f64 {
    let chars = q.text.chars().count() + q.options.iter().map(|o| o.chars().count()).sum::<usize>();
    let t = (0.06 * chars as f64).max(12.0);
    if numeric(q) {
        t.max(25.0)
    } else {
        t
    }
}

/// Domanda di calcolo: completamento con risposta numerica, o risposta multipla con tutte le
/// opzioni numeriche (es. «3,2 · 10⁻⁴ mol»).
pub fn numeric(q: &Question) -> bool {
    match q.kind {
        QKind::Fill => q.numeric.is_some(),
        QKind::Mcq => {
            !q.options.is_empty()
                && q.options.iter().all(|o| {
                    // un numero, al più con un'unità breve dopo
                    let t = o.trim().replace(',', ".").replace('−', "-");
                    let (num, rest) = t.split_once(' ').unwrap_or((&t, ""));
                    num.parse::<f64>().is_ok() && rest.chars().count() <= 12
                })
        }
    }
}

/// Risposta data in meno della soglia.
pub fn rushed(q: &Question, secs: f64) -> bool {
    secs < threshold(q)
}

/// Attesa prima di «Avanti» dopo un errore: 3 s, fino a 5 s per le spiegazioni lunghe
/// (un secondo in più ogni 150 caratteri).
pub fn wait_after_wrong(explanation_chars: usize) -> f64 {
    (3.0 + explanation_chars as f64 / 150.0).min(5.0)
}

/// Riga del riepilogo per le spiegazioni saltate dopo un errore (vedi `Item::skip_read`).
pub fn skipped_line(n: usize) -> Option<String> {
    match n {
        0 => None,
        1 => Some("1 spiegazione saltata: è qui sotto".into()),
        _ => Some(format!("{n} spiegazioni saltate: sono qui sotto")),
    }
}

/// Dalla terza giusta di fila ogni risposta giusta vale tanti punti in più.
pub const RUN_FROM: usize = 3;
pub const RUN_PTS: f64 = 10.0;

/// Punti in più per le giuste di fila di un quiz (risposte come in [`summary`]): al massimo metà
/// di `time_pts`, i punti presi col tempo in quel quiz. Le giuste di fretta non contano, né
/// spezzano la fila; un errore la spezza.
pub fn run_bonus(answers: &[(f64, bool, f64)], time_pts: f64) -> f64 {
    let (mut run, mut n) = (0, 0);
    for (secs, right, min) in answers {
        if !right {
            run = 0;
        } else if secs >= min {
            run += 1;
            n += usize::from(run >= RUN_FROM);
        }
    }
    (n as f64 * RUN_PTS).min((time_pts / 2.0).max(0.0)).floor()
}

/// Finestra mobile delle risposte di un quiz e decisione del banner.
#[derive(Debug, Clone, Default)]
pub struct Pace {
    recent: VecDeque<(bool, bool)>,
    answered: usize,
    last_banner: Option<usize>,
}

impl Pace {
    /// Una risposta confermata (`wrong`, `rushed`). `Some(n)` se va mostrato il banner, con `n`
    /// errori di fretta sulle ultime [`WINDOW`] risposte.
    pub fn push(&mut self, wrong: bool, rushed: bool) -> Option<usize> {
        self.answered += 1;
        self.recent.push_back((wrong, rushed));
        if self.recent.len() > WINDOW {
            self.recent.pop_front();
        }
        let n = self.recent.iter().filter(|(w, r)| *w && *r).count();
        let ready = self.last_banner.is_none_or(|k| self.answered >= k + COOLDOWN);
        if n >= RUSHED_WRONG && ready {
            self.last_banner = Some(self.answered);
            Some(n)
        } else {
            None
        }
    }
}

/// Testo del banner.
pub fn banner(n: usize) -> String {
    format!("Stai andando veloce: {n} errori su {WINDOW}. Rileggi con calma il testo e le opzioni.")
}

/// Riga del riepilogo: «2 risposte veloci, tutte e 2 sbagliate». `None` se non ce ne sono.
pub fn summary(answers: &[(f64, bool, f64)]) -> Option<String> {
    let rushed: Vec<&(f64, bool, f64)> = answers.iter().filter(|(s, _, t)| s < t).collect();
    if rushed.is_empty() {
        return None;
    }
    let wrong = rushed.iter().filter(|a| !a.1).count();
    // tutte giuste: veloce ma bene, niente da segnalare
    if wrong == 0 {
        return None;
    }
    let n = rushed.len();
    Some(match (n, wrong) {
        (1, _) => "1 risposta veloce, sbagliata".into(),
        (n, 1) => format!("{n} risposte veloci, 1 sbagliata"),
        (n, w) if n == w => format!("{n} risposte veloci, tutte e {n} sbagliate"),
        (n, w) => format!("{n} risposte veloci, {w} sbagliate"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(text: &str, options: &[&str]) -> Question {
        Question {
            id: "x".into(),
            topic: "t".into(),
            kind: QKind::Mcq,
            text: text.into(),
            options: options.iter().map(|s| s.to_string()).collect(),
            answer: Some(0),
            answers: vec![],
            numeric: None,
            explanation: String::new(),
            source: String::new(),
            difficulty: 1,
            book_ref: None,
            group: String::new(),
            figure: String::new(),
            figure_alt: String::new(),
        }
    }

    #[test]
    fn thresholds() {
        // testo breve: almeno 12 s
        assert_eq!(threshold(&q("Quale elemento è un gas nobile?", &["Elio", "Sodio", "Ferro", "Zolfo"])), 12.0);
        // testo lungo: 0,06 s a carattere
        let long = "a".repeat(400);
        assert!((threshold(&q(&long, &["uno", "due"])) - 0.06 * 406.0).abs() < 1e-9);
        // calcolo: almeno 25 s
        let calc = q("Quante moli in 9 g di acqua?", &["0,5 mol", "1 mol", "2 mol", "18 mol", "9 mol"]);
        assert!(numeric(&calc));
        assert_eq!(threshold(&calc), 25.0);
        assert!(rushed(&calc, 20.0) && !rushed(&calc, 26.0));
        assert!(!numeric(&q("Quale gas nobile?", &["Elio", "Azoto"])));
        let mut fill = q("Quanto fa 2+2?", &[]);
        fill.kind = QKind::Fill;
        assert!(!numeric(&fill));
        fill.numeric = Some(crate::model::Numeric { value: 4.0, tolerance: 0.0, unit: String::new() });
        assert!(numeric(&fill));
    }

    #[test]
    fn banner_needs_three_rushed_errors_in_five() {
        let mut p = Pace::default();
        // due errori di fretta e uno lento: niente
        assert_eq!(p.push(true, true), None);
        assert_eq!(p.push(false, true), None);
        assert_eq!(p.push(true, false), None);
        assert_eq!(p.push(true, true), None);
        // terzo errore di fretta nelle ultime cinque
        assert_eq!(p.push(true, true), Some(3));
    }

    #[test]
    fn window_is_five() {
        let mut p = Pace::default();
        p.push(true, true);
        p.push(true, true);
        for _ in 0..3 {
            assert_eq!(p.push(false, false), None);
        }
        // i primi due sono usciti dalla finestra: uno solo dentro
        assert_eq!(p.push(true, true), None);
    }

    #[test]
    fn at_most_once_every_ten() {
        let mut p = Pace::default();
        let shown: Vec<usize> = (1..=25).filter(|_| p.push(true, true).is_some()).collect();
        // alla 3ª risposta, poi alla 13ª e alla 23ª
        assert_eq!(shown, vec![3, 13, 23]);
    }

    #[test]
    fn bonus_for_right_answers_in_a_row() {
        let (ok, no, fast) = ((30.0, true, 12.0), (30.0, false, 12.0), (3.0, true, 12.0));
        assert_eq!(run_bonus(&[ok; 2], 9000.0), 0.0);
        assert_eq!(run_bonus(&[ok; 20], 3000.0), 180.0);
        // l'errore spezza la fila; la giusta di fretta non vale ma non la spezza
        assert_eq!(run_bonus(&[ok, ok, no, ok, ok], 9000.0), 0.0);
        assert_eq!(run_bonus(&[ok, ok, fast, ok], 9000.0), 10.0);
        assert_eq!(run_bonus(&[fast; 40], 9000.0), 0.0);
        // mai più di metà dei punti del tempo
        assert_eq!(run_bonus(&[ok; 40], 100.0), 50.0);
        assert_eq!(run_bonus(&[ok; 40], -5.0), 0.0);
    }

    #[test]
    fn wait_and_summary() {
        assert_eq!(skipped_line(0), None);
        assert!(skipped_line(1).unwrap().starts_with("1 spiegazione saltata"));
        assert!(skipped_line(4).unwrap().starts_with("4 spiegazioni saltate"));
        assert_eq!(wait_after_wrong(0), 3.0);
        assert_eq!(wait_after_wrong(150), 4.0);
        assert_eq!(wait_after_wrong(2000), 5.0);
        assert_eq!(summary(&[(30.0, false, 12.0)]), None);
        assert_eq!(summary(&[(5.0, true, 12.0)]), None);
        assert_eq!(
            summary(&[(5.0, false, 12.0), (8.0, true, 14.2), (40.0, false, 12.0)]).as_deref(),
            Some("2 risposte veloci, 1 sbagliata")
        );
        let fast = (5.0, false, 12.0);
        assert_eq!(summary(&[fast]).as_deref(), Some("1 risposta veloce, sbagliata"));
        assert_eq!(summary(&[fast, fast]).as_deref(), Some("2 risposte veloci, tutte e 2 sbagliate"));
        assert_eq!(summary(&[fast, fast, (5.0, true, 12.0)]).as_deref(), Some("3 risposte veloci, 2 sbagliate"));
    }
}
