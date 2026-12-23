//! Cronometro che parte da solo: aperti un quiz o le flashcard il tempo conta senza premere
//! «Scendi in pista», e si ferma uscendo. Un libro da solo no: lì si scende in pista a mano. I punti sono gli stessi di sempre (minuti ×
//! moltiplicatore, vedi [`crate::score`]); agli altri non si risulta in pista.

use crate::score::{Run, LONG_PIT};

/// Senza toccare niente per tanto, il cronometro si ferma (quiz lasciato aperto). Più lungo del
/// lettore: un calcolo su carta può durare qualche minuto.
pub const IDLE_SECS: i64 = 5 * 60;
/// Tra due battiti di solito passa un secondo: con un buco così il dispositivo dormiva.
pub const SLEEP_SECS: i64 = 30;
/// Uscita breve (tra un quiz e l'altro): il tempo fuori non conta, ma non è una sosta.
pub const GRACE_SECS: i64 = 2 * 60;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// si sta studiando: il cronometro va
    Go,
    /// fermo, dall'istante indicato
    Stop(i64),
}

#[derive(Debug, Clone, Default)]
pub struct AutoRun {
    /// che cosa si vede (domanda, risposta, pagina del libro): se cambia, si sta studiando
    seen: Option<String>,
    touch: i64,
    beat: i64,
    /// il ritmo all'ultima uscita, e quando
    out: Option<(Run, i64)>,
}

impl AutoRun {
    /// Ogni secondo: `what` descrive l'attività aperta (`None`: niente da studiare sullo schermo).
    pub fn beat(&mut self, what: Option<String>, now: i64) -> Step {
        let last = std::mem::replace(&mut self.beat, now);
        // il dispositivo dormiva: quel tempo non è studio (orologio indietro: si riparte da qui)
        if last > 0 && !(0..=SLEEP_SECS).contains(&(now - last)) {
            self.seen = None;
            return Step::Stop(last.min(now));
        }
        if what.is_none() {
            self.seen = None;
            return Step::Stop(now);
        }
        if self.seen != what {
            self.seen = what;
            self.touch = now;
        }
        if now - self.touch < IDLE_SECS {
            Step::Go
        } else {
            Step::Stop(now)
        }
    }

    /// Fino a quando il tempo è sicuro: oltre, il dispositivo dormiva.
    pub fn safe(&self, now: i64) -> i64 {
        if self.beat > 0 {
            now.min(self.beat + SLEEP_SECS)
        } else {
            now
        }
    }

    /// Si esce a `at`: il ritmo resta da parte.
    pub fn leave(&mut self, mut run: Run, at: i64) {
        run.pause(at);
        self.out = Some((run, at));
    }

    /// Il tratto con cui si riparte a `now`: quello di prima se si è usciti da poco (con le
    /// regole delle soste), altrimenti uno nuovo.
    pub fn enter(&mut self, now: i64) -> Run {
        match self.out.take() {
            Some((mut run, at)) if (0..=LONG_PIT).contains(&(now - at)) => {
                if now - at <= GRACE_SECS {
                    run.since = Some(now);
                } else {
                    run.resume(at, now);
                }
                run
            }
            _ => {
                let mut run = Run::default();
                run.start(now);
                run
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_800_000_000;

    fn s(t: &str) -> Option<String> {
        Some(t.to_string())
    }

    /// Punti di tratti di studio (secondi) separati da uscite (secondi).
    fn points(plan: &[(i64, i64)]) -> f64 {
        let mut a = AutoRun::default();
        let (mut t, mut pts) = (T0, 0.0);
        for &(study, out) in plan {
            let run = a.enter(t);
            for _ in 0..study {
                pts += run.score(t, 0, 0, 0).mult;
                t += 1;
            }
            a.leave(run, t);
            t += out;
        }
        pts
    }

    #[test]
    fn four_minutes_are_four_laps() {
        assert_eq!(points(&[(240, 0)]), 240.0);
    }

    #[test]
    fn short_exits_are_not_pit_stops() {
        // 10 quiz da 4 minuti con un minuto in mezzo valgono come 40 minuti di fila
        let row = points(&[(2400, 0)]);
        assert_eq!(points(&[(240, 60); 10]), row);
        assert_eq!(row, 1500.0 + 900.0 * 1.25);
        // con soste vere (3 minuti) valgono le regole delle soste; dopo mezz'ora si riparte da ×1
        assert!(points(&[(240, 180); 10]) < row);
        assert_eq!(points(&[(1500, 31 * 60), (600, 0)]), 2100.0);
    }

    #[test]
    fn a_real_break_after_a_step_gives_new_tyres() {
        let mut a = AutoRun::default();
        let run = a.enter(T0);
        a.leave(run, T0 + 1500);
        let run = a.enter(T0 + 1500 + 300);
        assert!(run.tyres_until > T0 + 1800);
        // dentro il margine no: non è una sosta
        let mut a = AutoRun::default();
        let run = a.enter(T0);
        a.leave(run, T0 + 1500);
        let run = a.enter(T0 + 1500 + 120);
        assert_eq!((run.tyres_until, run.pits.len(), run.acc), (0, 0, 1500));
    }

    #[test]
    fn stops_after_five_still_minutes_and_restarts_on_a_touch() {
        let mut a = AutoRun::default();
        for i in 0..IDLE_SECS {
            assert_eq!(a.beat(s("q1"), T0 + i), Step::Go, "{i}");
        }
        let t = T0 + IDLE_SECS;
        assert_eq!(a.beat(s("q1"), t), Step::Stop(t));
        assert_eq!(a.beat(s("q1"), t + 1), Step::Stop(t + 1));
        assert_eq!(a.beat(s("q1 A"), t + 2), Step::Go);
    }

    #[test]
    fn leaving_the_quiz_stops_and_coming_back_counts_as_a_touch() {
        let mut a = AutoRun::default();
        assert_eq!(a.beat(s("q1"), T0), Step::Go);
        assert_eq!(a.beat(None, T0 + 1), Step::Stop(T0 + 1));
        for i in 2..400 {
            a.beat(None, T0 + i);
        }
        assert_eq!(a.beat(s("q1"), T0 + 400), Step::Go);
    }

    #[test]
    fn sleeping_is_not_studying() {
        let mut a = AutoRun::default();
        assert_eq!(a.beat(s("q1"), T0), Step::Go);
        assert_eq!(a.safe(T0 + 3 * 3600), T0 + SLEEP_SECS);
        assert_eq!(a.beat(s("q1"), T0 + 3 * 3600), Step::Stop(T0));
        assert_eq!(a.beat(s("q1"), T0 + 3 * 3600 + 1), Step::Go);
        // orologio rimesso indietro
        assert_eq!(a.beat(s("q1"), T0), Step::Stop(T0));
    }
}
