#![allow(clippy::assertions_on_constants, clippy::field_reassign_with_default, clippy::identity_op)]
//! Casi limite del blocco di concentrazione, della bandiera gialla e del malus.
use super::*;

fn utc() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(0).unwrap()
}

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// 1° dicembre 2026, ore 9:00 UTC.
fn t0() -> i64 {
    midnight(&utc(), day(2026, 12, 1)) + 9 * 3600
}

const K1: &str = "2026-12-01";
const K2: &str = "2026-12-02";

/// Registro con `before` punti già fatti, blocco di `secs` secondi da t0 e `earned` punti fatti nel blocco.
fn block(secs: i64, before: f64, earned: f64) -> StudyLog {
    let mut log = StudyLog::default();
    log.pts.insert(K1.into(), before);
    log.focus_begin(t0(), t0() + secs, before);
    log.pts.insert(K1.into(), before + earned);
    log
}

// ---------- rottura: primo e ultimo secondo ----------

#[test]
fn break_at_first_second_costs_half_of_block_points() {
    let mut log = block(3600, 1000.0, 400.0);
    // rotto nello stesso istante dell'inizio: left = 1 → metà dei punti del blocco
    let lost = log.focus_break(t0(), 1400.0, &utc());
    assert_eq!(lost, 200.0);
    assert_eq!(log.pts[K1], 1200.0);
    assert_eq!(log.debuff_until, t0() + DEBUFF_SECS);
    assert_eq!(log.focus_broken, t0());
    assert!(log.focus.is_none());
}

#[test]
fn break_at_last_second_costs_almost_nothing_but_still_debuffs() {
    let mut log = block(3600, 0.0, 3600.0);
    log.focus_alive(t0() + 3599);
    let lost = log.focus_break(t0() + 3599, 3600.0, &utc());
    // left = 1/3600 → 3600 × 0,5 / 3600 = 0,5 → arrotondato (round: 0,5 → 1)
    assert_eq!(lost, 1.0);
    assert_eq!(log.debuff_until, t0() + 3599 + DEBUFF_SECS);
}

#[test]
fn break_when_alive_reached_until_is_not_a_break() {
    let mut log = block(3600, 0.0, 1000.0);
    log.focus_alive(t0() + 3600);
    assert_eq!(log.focus_break(t0() + 5000, 1000.0, &utc()), 0.0);
    assert_eq!(log.debuff_until, 0);
    assert_eq!(log.focus_broken, 0);
    assert!(log.focus.is_none());
}

#[test]
fn break_of_degenerate_block_until_before_start_is_free() {
    for until in [t0(), t0() - 100] {
        let mut log = StudyLog::default();
        log.pts.insert(K1.into(), 500.0);
        log.focus_begin(t0(), until, 0.0);
        assert_eq!(log.focus_break(t0() + 10, 500.0, &utc()), 0.0, "until={until}");
        assert_eq!(log.pts[K1], 500.0);
        assert_eq!(log.debuff_until, 0);
    }
    // break_penalty non esplode con span <= 0
    let b = FocusBlock { start: t0(), until: t0() - 50, ..Default::default() };
    assert_eq!(break_penalty(&b, t0(), 100.0), 0.0);
    let b = FocusBlock { start: t0(), until: t0(), ..Default::default() };
    assert_eq!(break_penalty(&b, t0() - 5, 100.0), 50.0);
}

// ---------- alive vecchio / nel futuro ----------

#[test]
fn stale_alive_before_start_is_clamped_to_start() {
    let mut log = block(3600, 0.0, 800.0);
    log.focus.as_mut().unwrap().alive = t0() - 9999;
    let lost = log.focus_break(t0() + 1800, 800.0, &utc());
    assert_eq!(lost, 400.0, "come rotto all'inizio: metà");
}

#[test]
fn alive_in_the_future_is_clamped_to_now() {
    let mut log = block(3600, 0.0, 800.0);
    log.focus.as_mut().unwrap().alive = t0() + 3000; // orologio andato avanti
    let lost = log.focus_break(t0() + 900, 800.0, &utc());
    // at = now = t0+900 → left = 0,75 → 800 × 0,5 × 0,75
    assert_eq!(lost, 300.0);
}

#[test]
fn alive_in_the_future_blocks_further_heartbeats_until_clock_catches_up() {
    let mut log = block(3600, 0.0, 0.0);
    log.focus.as_mut().unwrap().alive = t0() + 1000;
    assert!(!log.focus_alive(t0() + 500));
    assert!(!log.focus_alive(t0() + 1029));
    assert!(log.focus_alive(t0() + 1030));
}

#[test]
fn focus_alive_threshold_is_30_seconds() {
    let mut log = block(3600, 0.0, 0.0);
    assert!(!log.focus_alive(t0() + 29));
    assert!(log.focus_alive(t0() + 30));
    assert!(!log.focus_alive(t0() + 59));
    assert!(log.focus_alive(t0() + 60));
    let mut none = StudyLog::default();
    assert!(!none.focus_alive(t0()));
}

#[test]
fn break_detected_before_block_start_does_not_panic() {
    // now < start (orologio tornato indietro o blocco con inizio nel futuro): clamp(start, now)
    // con min > max va in panico
    let mut log = StudyLog::default();
    log.focus_begin(t0() + 100, t0() + 3700, 0.0);
    let _ = log.focus_break(t0(), 0.0, &utc());
}

// ---------- blocco allungato ----------

#[test]
fn extended_block_uses_new_span_for_penalty_and_does_not_count_as_expired() {
    let mut log = block(3600, 0.0, 1000.0);
    // +15′ come fa l'app: cambia solo until
    log.focus.as_mut().unwrap().until += 900;
    log.focus_alive(t0() + 3600);
    // al vecchio until il blocco non è finito: rottura vera
    let lost = log.focus_break(t0() + 3601, 1000.0, &utc());
    // left = 900 / 4500 = 0,2 → 1000 × 0,5 × 0,2
    assert_eq!(lost, 100.0);
    assert_eq!(log.debuff_until, t0() + 3601 + DEBUFF_SECS);
}

#[test]
fn extended_block_penalty_is_smaller_than_with_old_span_only_through_left() {
    let mut a = block(3600, 0.0, 1000.0);
    let mut b = a.clone();
    b.focus.as_mut().unwrap().until += 900;
    a.focus_alive(t0() + 1800);
    b.focus_alive(t0() + 1800);
    let la = a.focus_break(t0() + 1800, 1000.0, &utc());
    let lb = b.focus_break(t0() + 1800, 1000.0, &utc());
    assert_eq!(la, 250.0);
    assert_eq!(lb, 300.0, "span 4500, left 2700/4500 = 0,6");
}

// ---------- dopo la scadenza, due rotture ----------

#[test]
fn break_called_after_expiry_with_stale_alive_still_penalises() {
    // l'app era chiusa: l'ultimo «vivo» è 10 minuti prima della fine; la rottura si scopre dopo
    // la scadenza. Per progetto: rotto all'ultimo istante visto attivo.
    let mut log = block(3600, 0.0, 1000.0);
    log.focus.as_mut().unwrap().alive = t0() + 3000;
    let lost = log.focus_break(t0() + 7200, 1000.0, &utc());
    assert_eq!(lost, 83.0); // 1000 × 0,5 × 600/3600 = 83,3
}

#[test]
fn two_breaks_in_a_row_penalise_once() {
    let mut log = block(3600, 0.0, 1000.0);
    log.focus_alive(t0() + 1000);
    let first = log.focus_break(t0() + 1200, 1000.0, &utc());
    assert!(first > 0.0);
    let pts = log.pts[K1];
    let deb = log.debuff_until;
    assert_eq!(log.focus_break(t0() + 1300, 1000.0, &utc()), 0.0);
    assert_eq!(log.pts[K1], pts);
    assert_eq!(log.debuff_until, deb);
    assert_eq!(log.focus_broken, t0() + 1200);
}

#[test]
fn break_without_focus_does_nothing() {
    let mut log = StudyLog::default();
    assert_eq!(log.focus_break(t0(), 1000.0, &utc()), 0.0);
    assert_eq!(log.debuff_until, 0);
    assert_eq!(log.focus_done(t0(), &utc()), 0.0);
}

// ---------- punti totali che scendono ----------

#[test]
fn total_below_pts0_costs_nothing_but_debuffs() {
    let mut log = block(3600, 1000.0, 0.0);
    log.pts.insert(K1.into(), 900.0); // es. sub_span ha tolto punti
    let lost = log.focus_break(t0() + 100, 900.0, &utc());
    assert_eq!(lost, 0.0);
    assert_eq!(log.pts[K1], 900.0);
    assert_eq!(log.debuff_until, t0() + 100 + DEBUFF_SECS);
}

#[test]
fn penalty_is_capped_at_points_of_today_across_devices_and_combined_never_negative() {
    let mut other = StudyLog::default();
    other.pts.insert(K1.into(), 30.0);
    let mut log = StudyLog::default();
    log.set_other("b", other.own());
    // il blocco ha fatto 1000 punti secondo `total`, ma oggi ce ne sono solo 30 in tutto
    log.focus_begin(t0(), t0() + 3600, 0.0);
    let lost = log.focus_break(t0(), 1000.0, &utc());
    assert_eq!(lost, 30.0);
    assert_eq!(log.combined().pts[K1], 0.0);
    assert_eq!(log.pts[K1], -30.0, "il taglio sta tutto qui, anche sotto zero");
}

// ---------- mezzanotte ----------

#[test]
fn break_across_midnight_cuts_points_earned_before_midnight() {
    // blocco 23:00 → 00:30; 3000 punti fatti prima di mezzanotte (giorno 1), 100 dopo (giorno 2)
    let tz = utc();
    let start = midnight(&tz, day(2026, 12, 2)) - 3600;
    let mut log = StudyLog::default();
    log.focus_begin(start, start + 5400, 0.0);
    log.pts.insert(K1.into(), 3000.0);
    log.pts.insert(K2.into(), 100.0);
    let now = start + 4200; // 00:10
    log.focus_alive(now);
    let lost = log.focus_break(now, 3100.0, &tz);
    // atteso: penalità piena 3100 × 0,5 × (1200/5400) = 344, tolta dai punti del blocco;
    // ottenuto: tetto ai soli punti del giorno 2 (100)
    assert_eq!(lost, 344.0);
}

#[test]
fn yellow_flag_across_midnight_removes_bonus_earned_the_day_before() {
    let tz = utc();
    let start = midnight(&tz, day(2026, 12, 2)) - 3600;
    let mut log = StudyLog::default();
    log.focus_begin(start, start + 7200, 0.0);
    log.pts.insert(K1.into(), 2000.0);
    log.focus_bonus(1000.0); // bonus fatto prima di mezzanotte
    log.focus_session(start + 1800, false); // un quarto del blocco
                                            // fine del blocco dopo mezzanotte, giorno 2 senza punti
    let lost = log.focus_done(start + 7200, &tz);
    assert_eq!(lost, 750.0, "bonus × (1 − 1/4), da togliere dal giorno in cui è stato guadagnato");
}

// ---------- bandiera gialla ----------

#[test]
fn yellow_flag_then_break_applies_only_the_break_penalty() {
    let mut log = block(3600, 0.0, 1000.0);
    log.focus_bonus(600.0);
    log.focus_session(t0() + 600, false);
    assert!(log.focus.as_ref().unwrap().yellow(t0() + 700));
    log.focus_alive(t0() + 900);
    let lost = log.focus_break(t0() + 900, 1000.0, &utc());
    assert_eq!(lost, 375.0); // 1000 × 0,5 × 0,75
    assert_eq!(log.pts[K1], 625.0);
    // il blocco non c'è più: niente ricalcolo del bonus
    assert_eq!(log.focus_done(t0() + 3600, &utc()), 0.0);
    assert_eq!(log.pts[K1], 625.0);
}

#[test]
fn yellow_flag_ignored_after_expiry_and_second_stop_does_not_move_it() {
    let mut log = block(3600, 0.0, 0.0);
    log.focus_session(t0() + 3600, false); // now == until: fuori
    assert_eq!(log.focus.as_ref().unwrap().stop, 0);
    log.focus_session(t0() + 100, false);
    log.focus_session(t0() + 200, false);
    assert_eq!(log.focus.as_ref().unwrap().stop, t0() + 100);
    // rientrare senza bandiera non fa nulla
    let mut clean = block(3600, 0.0, 0.0);
    clean.focus_session(t0() + 100, true);
    assert!(!clean.focus.as_ref().unwrap().resumed);
    // senza blocco, nessun effetto
    let mut none = StudyLog::default();
    none.focus_session(t0(), false);
    assert!(none.focus.is_none());
}

/// Segnalato il 23/12: concentrazione finita da sola sul PC, poi «bonus sospeso». La sessione si
/// chiude qualche secondo prima della fine (orologi sfasati fra due propri dispositivi): il blocco
/// è fatto, niente bandiera gialla e nessun punto tolto, neanche per una bandiera già alzata.
#[test]
fn closing_in_the_last_minute_is_a_finished_block() {
    for prima in [1, 20, 60] {
        let mut log = block(3600, 0.0, 1000.0);
        log.focus_bonus(500.0);
        let at = t0() + 3600 - prima;
        log.focus_session(at, false);
        assert!(!log.focus.as_ref().unwrap().yellow(at), "{prima} s prima");
        // bandiera alzata da una versione precedente
        log.focus.as_mut().unwrap().stop = at;
        assert!(!log.focus.as_ref().unwrap().yellow(at), "{prima} s prima");
        assert_eq!(log.focus_done(t0() + 3600, &utc()), 0.0);
        assert_eq!(log.debuff_until, 0);
    }
    // uscire davvero prima resta punito
    let mut log = block(3600, 0.0, 1000.0);
    log.focus_bonus(500.0);
    log.focus_session(t0() + 1800, false);
    assert!(log.focus.as_ref().unwrap().yellow(t0() + 1800));
    assert_eq!(log.focus_done(t0() + 3600, &utc()), 250.0);
    // e un blocco di pochi minuti non diventa tutto «ultimo minuto»
    let mut log = block(300, 0.0, 1000.0);
    log.focus_session(t0() + 200, false);
    assert!(log.focus.as_ref().unwrap().yellow(t0() + 200));
}

#[test]
fn an_update_takes_back_the_flag_it_raised() {
    let mut log = block(3600, 0.0, 1000.0);
    log.focus_stamp("1");
    log.focus_session(t0() + 1000, false);
    log.focus_alive(t0() + 1060);
    assert!(log.focus_stamp("2"));
    assert!(!log.focus.as_ref().unwrap().yellow(t0() + 1100));
    // «Termina» vero, aggiornata molto dopo: resta
    log.focus_session(t0() + 1200, false);
    log.focus_alive(t0() + 2400);
    assert!(log.focus_stamp("3"));
    assert!(log.focus.as_ref().unwrap().yellow(t0() + 2400));
}

#[test]
fn closing_from_a_device_whose_block_ended_is_not_quitting() {
    let s = |focus_until| Status { focus_until, ..Default::default() };
    assert!(s(t0()).focus_finished(t0() + 5));
    assert!(s(t0() + 30).focus_finished(t0()), "orologi sfasati");
    assert!(!s(t0() + 600).focus_finished(t0()));
    assert!(!s(0).focus_finished(t0()), "nessun blocco là: è un Termina normale");
}

/// Il rientro in pista vale fino all'ultimo secondo.
#[test]
fn coming_back_counts_until_the_end() {
    let mut log = block(3600, 0.0, 1000.0);
    log.focus_bonus(500.0);
    log.focus_session(t0() + 600, false);
    log.focus_session(t0() + 3590, true);
    assert_eq!(log.focus_done(t0() + 3600, &utc()), 0.0);
}

#[test]
fn yellow_flag_ends_at_until() {
    let mut log = block(3600, 0.0, 0.0);
    log.focus_session(t0() + 100, false);
    let b = log.focus.as_ref().unwrap();
    assert!(b.yellow(t0() + 3599));
    assert!(!b.yellow(t0() + 3600));
    assert!(!FocusBlock::default().yellow(0));
}

// ---------- bonus: stop == 0 / > 0 / resumed ----------

#[test]
fn bonus_accumulates_before_stop_and_ignores_negative_and_after_stop() {
    let mut log = block(3600, 0.0, 0.0);
    log.focus_bonus(100.0);
    log.focus_bonus(-50.0);
    log.focus_bonus(0.0);
    assert_eq!(log.focus.as_ref().unwrap().bonus, 100.0);
    log.focus_session(t0() + 10, false);
    log.focus_bonus(100.0);
    log.focus_session(t0() + 20, true);
    log.focus_bonus(100.0); // anche dopo il rientro, stop > 0
    assert_eq!(log.focus.as_ref().unwrap().bonus, 100.0);
    // senza blocco
    let mut none = StudyLog::default();
    none.focus_bonus(10.0);
    assert!(none.focus.is_none());
}

#[test]
fn done_without_stop_or_after_resume_removes_nothing() {
    let mut a = block(3600, 0.0, 500.0);
    a.focus_bonus(300.0);
    assert_eq!(a.focus_done(t0() + 3600, &utc()), 0.0);
    assert_eq!(a.pts[K1], 500.0);
    let mut b = block(3600, 0.0, 500.0);
    b.focus_bonus(300.0);
    b.focus_session(t0() + 100, false);
    b.focus_session(t0() + 200, true);
    assert_eq!(b.focus_done(t0() + 3600, &utc()), 0.0);
}

#[test]
fn done_with_stop_removes_bonus_for_the_part_not_done() {
    // stop all'inizio: tutto il bonus perso; a metà: metà; alla fine: niente
    for (stop, expected) in [(0, 1000.0), (1800, 500.0), (3599, 0.0)] {
        let mut log = block(3600, 0.0, 5000.0);
        log.focus_bonus(1000.0);
        log.focus_session(t0() + stop, false);
        assert_eq!(log.focus_done(t0() + 3600, &utc()), expected, "stop={stop}");
    }
}

#[test]
fn done_cannot_remove_more_than_todays_points() {
    let mut log = StudyLog::default();
    log.pts.insert(K1.into(), 100.0);
    log.focus_begin(t0(), t0() + 3600, 0.0);
    log.focus_bonus(1000.0);
    log.focus_session(t0() + 1, false);
    assert_eq!(log.focus_done(t0() + 3600, &utc()), 100.0);
    assert_eq!(log.pts[K1], 0.0);
}

#[test]
fn done_with_negative_day_points_does_not_add_points() {
    // dopo una rottura unita il giorno può stare sotto zero su questo dispositivo
    let mut log = StudyLog::default();
    log.pts.insert(K1.into(), -25.0);
    log.focus_begin(t0(), t0() + 3600, 0.0);
    log.focus_bonus(100.0);
    log.focus_session(t0() + 1, false);
    let lost = log.focus_done(t0() + 3600, &utc());
    assert!(lost >= 0.0, "punti persi negativi: {lost}");
    assert!(log.pts[K1] <= -25.0, "i punti non devono salire: {}", log.pts[K1]);
}

#[test]
fn done_with_stop_before_start_loses_whole_bonus() {
    let mut log = block(3600, 0.0, 2000.0);
    log.focus_bonus(500.0);
    log.focus.as_mut().unwrap().stop = t0() - 100;
    assert_eq!(log.focus_done(t0() + 3600, &utc()), 500.0);
}

// ---------- malus sovrapposti ----------

#[test]
fn debuff_overlap_keeps_the_longer_one() {
    let mut log = block(3600, 0.0, 100.0);
    log.debuff_until = t0() + 100 + DEBUFF_SECS + 5000; // già più lungo del nuovo
    log.focus_break(t0() + 100, 100.0, &utc());
    assert_eq!(log.debuff_until, t0() + 100 + DEBUFF_SECS + 5000);

    let mut log = block(3600, 0.0, 100.0);
    log.debuff_until = t0() + 200; // quasi finito: si allunga
    log.focus_break(t0() + 100, 100.0, &utc());
    assert_eq!(log.debuff_until, t0() + 100 + DEBUFF_SECS);
}

#[test]
fn combined_takes_max_debuff_and_broken_across_devices() {
    let mut log = StudyLog { debuff_until: 100, focus_broken: 50, ..Default::default() };
    log.set_other("a", DevLog { debuff_until: 300, focus_broken: 20, ..Default::default() });
    log.set_other("b", DevLog { debuff_until: 200, focus_broken: 90, ..Default::default() });
    let c = log.combined();
    assert_eq!(c.debuff_until, 300);
    assert_eq!(c.focus_broken, 90);
    assert!(c.focus.is_none(), "il blocco è solo di questo dispositivo");
}

// ---------- rottura su un altro dispositivo ----------

#[test]
fn broken_elsewhere_window_and_ordering() {
    let mut log = block(3600, 0.0, 0.0);
    let set = |log: &mut StudyLog, at: i64| {
        log.set_other("b", DevLog { focus_broken: at, ..Default::default() });
    };
    set(&mut log, 0);
    assert_eq!(log.focus_broken_elsewhere(), None);
    set(&mut log, t0() - 61);
    assert_eq!(log.focus_broken_elsewhere(), None, "di un blocco precedente");
    set(&mut log, t0() - 60);
    assert_eq!(log.focus_broken_elsewhere(), Some(t0() - 60), "tolleranza di 60 s");
    set(&mut log, t0() + 100);
    assert_eq!(log.focus_broken_elsewhere(), Some(t0() + 100));
    set(&mut log, t0() + 3600);
    assert_eq!(log.focus_broken_elsewhere(), None, "dopo la fine del blocco");
    // già seguita o rotta qui dopo: non conta
    set(&mut log, t0() + 100);
    log.focus_broken = t0() + 100;
    assert_eq!(log.focus_broken_elsewhere(), None);
    // senza blocco
    let mut none = StudyLog::default();
    none.set_other("b", DevLog { focus_broken: t0(), ..Default::default() });
    assert_eq!(none.focus_broken_elsewhere(), None);
}

#[test]
fn old_broken_of_previous_block_close_to_new_start_must_not_close_new_block() {
    // B ha rotto il suo blocco precedente 30 s prima che qui parta un blocco nuovo
    let mut log = StudyLog::default();
    log.set_other("b", DevLog { focus_broken: t0() - 30, ..Default::default() });
    log.focus_begin(t0(), t0() + 3600, 0.0);
    assert_eq!(log.focus_broken_elsewhere(), None);
}

#[test]
fn follow_break_closes_without_second_penalty_and_never_lowers_broken() {
    let mut log = block(3600, 0.0, 1000.0);
    log.focus_broken = t0() + 500;
    log.focus_follow_break(t0() + 100);
    assert!(log.focus.is_none());
    assert_eq!(log.focus_broken, t0() + 500);
    assert_eq!(log.pts[K1], 1000.0, "nessun taglio");
    assert_eq!(log.debuff_until, 0, "nessun secondo malus qui");
    // dopo aver seguito, il vecchio focus_broken non chiude un blocco nuovo
    log.set_other("b", DevLog { focus_broken: t0() + 100, ..Default::default() });
    log.focus_begin(t0() + 4000, t0() + 7600, 0.0);
    assert_eq!(log.focus_broken_elsewhere(), None);
}

#[test]
fn local_break_then_new_block_ignores_other_devices_older_break() {
    let mut log = block(3600, 0.0, 100.0);
    log.set_other("b", DevLog { focus_broken: t0() + 50, ..Default::default() });
    log.focus_break(t0() + 100, 100.0, &utc());
    log.focus_begin(t0() + 200, t0() + 3800, 0.0);
    assert_eq!(log.focus_broken_elsewhere(), None);
}

#[test]
fn near_simultaneous_breaks_on_two_devices_penalise_the_block_once() {
    // A e B nello stesso blocco (A unito a B); rompono quasi insieme, prima di sincronizzarsi
    let now = t0() + 1800;
    let mut b = StudyLog::default();
    b.pts.insert(K1.into(), 100.0);
    b.focus_begin(t0(), t0() + 3600, 0.0);
    let mut a = StudyLog::default();
    a.set_other("b", b.own());
    a.focus_begin(t0(), t0() + 3600, 0.0);
    b.set_other("a", a.own());
    a.focus_alive(now);
    b.focus_alive(now);
    let la = a.focus_break(now, 100.0, &utc());
    let lb = b.focus_break(now + 1, 100.0, &utc());
    // ora si sincronizzano: B ha rotto per secondo e restituisce il suo taglio
    a.set_other("b", b.own());
    b.set_other("a", a.own());
    a.set_other("b", b.own());
    assert_eq!((la, lb), (25.0, 25.0), "prima di sentirsi ognuno taglia");
    assert_eq!(a.combined().pts[K1], 75.0, "il blocco è uno: il taglio conta una volta sola");
    assert_eq!(b.combined().pts[K1], 75.0);
}

// ---------- compatibilità JSON ----------

#[test]
fn old_study_log_json_without_new_fields_still_loads() {
    let old = r#"{"days":{"2026-12-01":120},"pts":{"2026-12-01":120.0},"others":{"x":{"days":{"2026-12-01":5}}}}"#;
    let log: StudyLog = serde_json::from_str(old).unwrap();
    assert!(log.focus.is_none());
    assert_eq!(log.debuff_until, 0);
    assert_eq!(log.focus_broken, 0);
    assert_eq!(log.others["x"].debuff_until, 0);
    assert_eq!(log.others["x"].focus_broken, 0);
    assert_eq!(log.combined().days["2026-12-01"], 125);
}

#[test]
fn old_focus_block_json_without_bonus_stop_resumed_loads() {
    let old = r#"{"focus":{"start":10,"until":20,"pts0":1.5,"alive":12}}"#;
    let log: StudyLog = serde_json::from_str(old).unwrap();
    let b = log.focus.unwrap();
    assert_eq!((b.start, b.until, b.pts0, b.alive), (10, 20, 1.5, 12));
    assert_eq!((b.bonus, b.stop, b.resumed), (0.0, 0, false));
}

#[test]
fn old_dev_log_json_and_empty_object_load() {
    let d: DevLog = serde_json::from_str("{}").unwrap();
    assert_eq!(d, DevLog::default());
    let d: DevLog = serde_json::from_str(r#"{"days":{"2026-12-01":9},"pts":{"2026-12-01":9.0}}"#).unwrap();
    assert_eq!((d.debuff_until, d.focus_broken), (0, 0));
    // campi sconosciuti (di una versione futura) ignorati
    let s: StudyLog = serde_json::from_str(r#"{"nuovo":1,"debuff_until":7}"#).unwrap();
    assert_eq!(s.debuff_until, 7);
}

#[test]
fn zero_fields_are_not_serialised_and_values_roundtrip() {
    let s = serde_json::to_string(&StudyLog::default()).unwrap();
    assert!(!s.contains("focus") && !s.contains("debuff"), "{s}");
    let d = serde_json::to_string(&DevLog::default()).unwrap();
    assert!(!d.contains("focus") && !d.contains("debuff"), "{d}");
    let mut log = block(3600, 10.0, 5.0);
    log.focus_bonus(3.0);
    log.focus_session(t0() + 5, false);
    log.debuff_until = 42;
    log.focus_broken = 41;
    log.set_other("x", DevLog { debuff_until: 9, focus_broken: 8, ..Default::default() });
    let back: StudyLog = serde_json::from_str(&serde_json::to_string(&log).unwrap()).unwrap();
    assert_eq!(back.focus, log.focus);
    assert_eq!((back.debuff_until, back.focus_broken), (42, 41));
    assert_eq!(back.others["x"].focus_broken, 8);
    // un blocco senza bandiera non scrive stop/resumed
    let plain = serde_json::to_string(&block(3600, 0.0, 0.0).focus).unwrap();
    assert!(!plain.contains("stop") && !plain.contains("resumed"), "{plain}");
}

#[test]
fn own_and_from_devlog_keep_malus_fields() {
    let mut log = StudyLog { debuff_until: 5, focus_broken: 4, ..Default::default() };
    log.pts.insert(K1.into(), 1.0);
    let own = log.own();
    assert_eq!((own.debuff_until, own.focus_broken), (5, 4));
    let back: StudyLog = own.into();
    assert_eq!((back.debuff_until, back.focus_broken), (5, 4));
}
