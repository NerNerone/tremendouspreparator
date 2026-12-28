//! Obiettivo di squadra della settimana e gara breve prima dell'appello. Si vede il totale e il
//! proprio pezzo, mai chi manca.

use crate::group::Status;
use chrono::{Datelike, Duration, NaiveDate};

/// Ripassi (risposte e carte) a testa in una settimana.
pub const EACH: u32 = 200;
/// Chi non si vede da più giorni non alza il traguardo.
pub const ACTIVE_DAYS: i64 = 14;
/// Giorni della gara breve prima dell'appello.
pub const SPRINT: i64 = 7;

/// Il lunedì di un giorno, com'è scritto in [`crate::group::Prof::week`].
pub fn week_key(d: NaiveDate) -> String {
    (d - Duration::days(d.weekday().num_days_from_monday() as i64)).format("%Y-%m-%d").to_string()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Goal {
    pub done: u32,
    pub target: u32,
    pub mine: u32,
}

/// L'obiettivo di questa settimana. `members`: stato, se sono io, ultima volta visto (secondi Unix).
/// `None` in meno di due.
pub fn goal<'a>(members: impl Iterator<Item = (&'a Status, bool, i64)>, today: NaiveDate, now: i64) -> Option<Goal> {
    let week = week_key(today);
    let (mut g, mut n) = (Goal::default(), 0);
    for (s, me, seen) in members {
        // le versioni di prima non mandano i ripassi della settimana: non alzano il traguardo
        let Some(p) = s.prof.as_ref().filter(|p| !p.week.is_empty()) else { continue };
        if !me && now - seen > ACTIVE_DAYS * 86_400 {
            continue;
        }
        n += 1;
        let reps = if p.week == week { p.reps_week } else { 0 };
        g.done = g.done.saturating_add(reps);
        if me {
            g.mine = reps;
        }
    }
    g.target = n * EACH;
    (n >= 2).then_some(g)
}

/// Punti fatti dal primo giorno della gara breve (7 giorni prima dell'appello) a oggi. Il giorno
/// dell'esame non conta: si finisce la sera prima. Oggi è `today_pts`, gli altri giorni dalla storia.
pub fn sprint_pts(s: &Status, today_pts: f64, today: NaiveDate, exam: NaiveDate) -> f64 {
    let from = (today - (exam - Duration::days(SPRINT))).num_days().clamp(0, SPRINT);
    let past = s.hist.as_ref().map(|h| h.pts_on(today)).unwrap_or_default();
    let before: u64 = past.iter().skip(1).take(from as usize).map(|&v| u64::from(v)).sum();
    before as f64 + if today < exam { today_pts } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::group::{Hist, Prof};

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    fn who(week: &str, reps: u32) -> Status {
        Status { prof: Some(Prof { week: week.into(), reps_week: reps, ..Default::default() }), ..Default::default() }
    }

    #[test]
    fn team_goal() {
        // mercoledì 23 dicembre 2026: la settimana parte da lunedì 21
        let (today, now) = (d("2026-12-23"), 1_798_000_000);
        assert_eq!(week_key(today), "2026-12-21");
        let me = who("2026-12-21", 112);
        let old = who("", 0);
        let last_week = who("2026-12-14", 500);
        let gone = who("2026-11-02", 9);
        assert_eq!(goal([(&me, true, now), (&old, false, now)].into_iter(), today, now), None);
        let all = [(&me, true, now), (&last_week, false, now - 86_400), (&gone, false, now - 40 * 86_400)];
        assert_eq!(goal(all.into_iter(), today, now), Some(Goal { done: 112, target: 400, mine: 112 }));
    }

    #[test]
    fn sprint_ends_the_evening_before() {
        let h = Hist {
            day: "2026-12-23".into(),
            secs: vec![1; 10],
            pts: vec![5, 10, 20, 40, 80, 160, 320, 640, 1280, 1],
            ..Default::default()
        };
        let s = Status { hist: Some(h), ..Default::default() };
        let t = d("2026-12-23");
        assert_eq!(sprint_pts(&s, 7.0, t, d("2026-12-30")), 7.0, "primo giorno: solo oggi");
        assert_eq!(sprint_pts(&s, 7.0, t, d("2026-12-26")), 7.0 + 10.0 + 20.0 + 40.0 + 80.0);
        assert_eq!(sprint_pts(&s, 7.0, t, t), 1270.0, "il giorno dell'esame non conta");
    }

    #[test]
    fn goal_and_sprint_do_not_overflow_u32() {
        let t = d("2026-12-23");
        let wk = week_key(t);
        let a = who(&wk, u32::MAX);
        let b = who(&wk, u32::MAX);
        let g = goal([(&a, true, 100), (&b, false, 100)].into_iter(), t, 100).unwrap();
        assert_eq!(g.done, u32::MAX);
        let s = Status {
            hist: Some(Hist { day: "2026-12-23".into(), pts: vec![0, u32::MAX, u32::MAX], ..Default::default() }),
            ..Default::default()
        };
        assert!(sprint_pts(&s, 0.0, t, d("2026-12-26")) >= u32::MAX as f64 * 2.0 - 1.0);
    }
}
