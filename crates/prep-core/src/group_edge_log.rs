#![allow(clippy::assertions_on_constants, clippy::field_reassign_with_default, clippy::identity_op)]
//! Casi limite del registro di studio tra più dispositivi (StudyLog, DevLog, Status, combine).
use super::*;
use chrono::offset::LocalResult;
use chrono::{FixedOffset, NaiveDateTime, Offset, Weekday};

// ---------- fuso Europe/Rome a mano (chrono-tz non c'è) ----------

#[derive(Clone, Copy, Debug)]
struct Rome;
#[derive(Clone, Copy, Debug)]
struct RomeOff(i32);

impl Offset for RomeOff {
    fn fix(&self) -> FixedOffset {
        FixedOffset::east_opt(self.0).unwrap()
    }
}

fn last_sunday(y: i32, m: u32) -> NaiveDate {
    let next = if m == 12 { NaiveDate::from_ymd_opt(y + 1, 1, 1) } else { NaiveDate::from_ymd_opt(y, m + 1, 1) };
    let mut d = next.unwrap() - Duration::days(1);
    while d.weekday() != Weekday::Sun {
        d -= Duration::days(1);
    }
    d
}

/// Scarto di Roma all'istante UTC: ora legale dall'ultima domenica di marzo alle 01:00 UTC
/// all'ultima di ottobre alle 01:00 UTC.
fn rome_off(utc: NaiveDateTime) -> i32 {
    let y = utc.year();
    let s = last_sunday(y, 3).and_hms_opt(1, 0, 0).unwrap();
    let e = last_sunday(y, 10).and_hms_opt(1, 0, 0).unwrap();
    if utc >= s && utc < e {
        7200
    } else {
        3600
    }
}

impl TimeZone for Rome {
    type Offset = RomeOff;
    fn from_offset(_: &RomeOff) -> Rome {
        Rome
    }
    fn offset_from_local_date(&self, l: &NaiveDate) -> LocalResult<RomeOff> {
        self.offset_from_local_datetime(&l.and_hms_opt(12, 0, 0).unwrap())
    }
    fn offset_from_local_datetime(&self, l: &NaiveDateTime) -> LocalResult<RomeOff> {
        let ok = |off: i32| rome_off(*l - Duration::seconds(off as i64)) == off;
        match (ok(7200), ok(3600)) {
            (true, true) => LocalResult::Ambiguous(RomeOff(7200), RomeOff(3600)),
            (true, false) => LocalResult::Single(RomeOff(7200)),
            (false, true) => LocalResult::Single(RomeOff(3600)),
            _ => LocalResult::None,
        }
    }
    fn offset_from_utc_date(&self, u: &NaiveDate) -> RomeOff {
        self.offset_from_utc_datetime(&u.and_hms_opt(12, 0, 0).unwrap())
    }
    fn offset_from_utc_datetime(&self, u: &NaiveDateTime) -> RomeOff {
        RomeOff(rome_off(*u))
    }
}

fn utc(y: i32, m: u32, d: u32, h: u32, mi: u32) -> i64 {
    NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap().and_utc().timestamp()
}
/// Istante dell'ora locale di Roma (la prima, se ambigua).
fn rome(y: i32, m: u32, d: u32, h: u32, mi: u32) -> i64 {
    let l = NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap();
    Rome.from_local_datetime(&l).earliest().unwrap().timestamp()
}
fn nd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}
fn key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}
const ONE: crate::score::Score = crate::score::Score::ONE;

#[test]
fn rome_tz_sanity() {
    // 29 marzo 2026: 02:00 CET diventa 03:00 CEST; 25 ottobre 2026: 03:00 CEST torna 02:00 CET
    assert_eq!(rome_off(NaiveDate::from_ymd_opt(2026, 3, 29).unwrap().and_hms_opt(0, 59, 59).unwrap()), 3600);
    assert_eq!(rome_off(NaiveDate::from_ymd_opt(2026, 3, 29).unwrap().and_hms_opt(1, 0, 0).unwrap()), 7200);
    assert_eq!(midnight(&Rome, nd(2026, 3, 30)) - midnight(&Rome, nd(2026, 3, 29)), 23 * 3600);
    assert_eq!(midnight(&Rome, nd(2026, 10, 26)) - midnight(&Rome, nd(2026, 10, 25)), 25 * 3600);
    assert_eq!(midnight(&Rome, nd(2026, 1, 2)) - midnight(&Rome, nd(2026, 1, 1)), 24 * 3600);
}

// ---------- add_span / add_points ----------

#[test]
fn span_across_midnight_is_split() {
    let mut log = StudyLog::default();
    let t = rome(2026, 11, 12, 23, 0);
    log.add_span(t, t + 7200, "Quiz · Fisica", &Rome);
    assert_eq!(log.day(nd(2026, 11, 12)), 3600);
    assert_eq!(log.day(nd(2026, 11, 13)), 3600);
    assert_eq!(log.total(), 7200);
    assert_eq!(log.what(nd(2026, 11, 13)), vec![("Quiz · Fisica".to_string(), 3600)]);
}

#[test]
fn zero_and_negative_spans_record_nothing() {
    let mut log = StudyLog::default();
    let t = 1_800_000_000;
    log.add_span(t, t, "x", &Rome);
    log.add_span(t + 10, t, "x", &Rome);
    log.add_points(t, t, 2.0, &Rome);
    log.add_points(t + 10, t, 2.0, &Rome);
    log.sub_span(t, t, 1.0, &Rome);
    log.sub_span(t + 10, t, 1.0, &Rome);
    assert!(log.days.is_empty() && log.what.is_empty() && log.pts.is_empty());
}

#[test]
fn blank_activity_becomes_studio() {
    let mut log = StudyLog::default();
    let t = rome(2026, 11, 12, 10, 0);
    log.add_span(t, t + 60, "   ", &Rome);
    log.add_span(t + 60, t + 120, "  Quiz  ", &Rome);
    let w = log.what(nd(2026, 11, 12));
    assert!(w.contains(&("Studio".to_string(), 60)) && w.contains(&("Quiz".to_string(), 60)));
}

#[test]
fn spring_forward_day_has_23_hours() {
    let mut log = StudyLog::default();
    log.add_span(midnight(&Rome, nd(2026, 3, 29)), midnight(&Rome, nd(2026, 3, 30)), "x", &Rome);
    assert_eq!(log.day(nd(2026, 3, 29)), 23 * 3600);
    assert_eq!(log.day(nd(2026, 3, 30)), 0);
    assert_eq!(log.total(), 23 * 3600);
}

#[test]
fn fall_back_day_has_25_hours_and_midnight_after_is_exact() {
    let mut log = StudyLog::default();
    log.add_span(midnight(&Rome, nd(2026, 10, 25)), midnight(&Rome, nd(2026, 10, 26)), "x", &Rome);
    assert_eq!(log.day(nd(2026, 10, 25)), 25 * 3600);
    assert_eq!(log.day(nd(2026, 10, 26)), 0);
    // un'ora a cavallo della mezzanotte che segue il cambio
    let m = midnight(&Rome, nd(2026, 10, 26));
    let mut l2 = StudyLog::default();
    l2.add_span(m - 1800, m + 1800, "x", &Rome);
    assert_eq!((l2.day(nd(2026, 10, 25)), l2.day(nd(2026, 10, 26))), (1800, 1800));
}

#[test]
fn clock_on_dst_days_has_exact_boundaries() {
    // 29 marzo 2026, 03:30 CEST (= 01:30 UTC): oggi inizia alle 23:00 UTC del 28
    let c = Clock::new(utc(2026, 3, 29, 1, 30), &Rome);
    assert_eq!(c.today, nd(2026, 3, 29));
    assert_eq!(c.day0, utc(2026, 3, 28, 23, 0));
    assert_eq!(c.week0, utc(2026, 3, 22, 23, 0)); // lunedì 23 marzo 00:00 CET
    assert_eq!(c.month0, utc(2026, 2, 28, 23, 0)); // 1 marzo 00:00 CET
                                                   // lunedì 30 marzo 00:00 CEST = 29 marzo 22:00 UTC
    let c = Clock::new(utc(2026, 3, 29, 22, 0), &Rome);
    assert_eq!(c.today, nd(2026, 3, 30));
    assert_eq!(c.week0, c.day0);
    // l'ultimo secondo del 29 è ancora il 29
    let c = Clock::new(utc(2026, 3, 29, 21, 59) + 59, &Rome);
    assert_eq!(c.today, nd(2026, 3, 29));
}

#[test]
fn clock_in_the_repeated_hour_keeps_the_day() {
    // 25 ottobre 2026: le 02:30 ci sono due volte (00:30 e 01:30 UTC)
    for t in [utc(2026, 10, 25, 0, 30), utc(2026, 10, 25, 1, 30)] {
        let c = Clock::new(t, &Rome);
        assert_eq!(c.today, nd(2026, 10, 25));
        assert_eq!(c.day0, utc(2026, 10, 24, 22, 0));
    }
}

/// Generatore congruenziale per i test (nessuna dipendenza).
fn lcg(s: &mut u64) -> u64 {
    *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *s >> 33
}

#[test]
fn spans_conserve_seconds_and_points_around_dst_and_new_year() {
    let windows = [
        (utc(2026, 3, 27, 0, 0), utc(2026, 4, 2, 0, 0)),
        (utc(2026, 10, 23, 0, 0), utc(2026, 10, 28, 0, 0)),
        (utc(2026, 12, 29, 0, 0), utc(2027, 1, 3, 0, 0)),
    ];
    let mut seed = 7u64;
    for (a, b) in windows {
        for _ in 0..200 {
            let start = a + (lcg(&mut seed) as i64) % (b - a - 40_000);
            let len = (lcg(&mut seed) as i64) % (6 * 3600 + 1);
            let end = start + len;
            let mult = 1.0 + (lcg(&mut seed) % 5) as f64 * 0.25;
            let mut log = StudyLog::default();
            log.add_span(start, end, "x", &Rome);
            log.add_points(start, end, mult, &Rome);
            assert_eq!(log.total() as i64, len);
            let w: u64 = log.what.values().flat_map(|m| m.values()).sum();
            assert_eq!(w as i64, len);
            let p: f64 = log.pts.values().sum();
            assert!((p - len as f64 * mult).abs() < 1e-6);
            // ogni giorno: esattamente l'intersezione con [mezzanotte, mezzanotte successiva)
            for (k, v) in &log.days {
                let d = NaiveDate::parse_from_str(k, "%Y-%m-%d").unwrap();
                let (m0, m1) = (midnight(&Rome, d), midnight(&Rome, d + Duration::days(1)));
                assert_eq!(*v as i64, (end.min(m1) - start.max(m0)).max(0), "giorno {k}");
            }
            // sub_span dello stesso tratto riporta a zero
            log.sub_span(start, end, mult, &Rome);
            assert_eq!(log.total(), 0);
            assert!(log.pts.values().all(|v| v.abs() < 1e-6));
        }
    }
}

#[test]
fn long_span_is_not_capped_by_add_span() {
    // add_span non applica il tetto di 6 ore (vale solo per il tratto «in corso»): documentato
    let mut log = StudyLog::default();
    let t = rome(2026, 11, 12, 8, 0);
    log.add_span(t, t + 10 * 3600, "x", &Rome);
    assert_eq!(log.total(), 10 * 3600);
}

// ---------- settimana / mese / anno ----------

#[test]
fn new_year_week_and_month() {
    let mut log = StudyLog::default();
    let t = rome(2026, 12, 31, 23, 30);
    log.add_span(t, t + 3600, "x", &Rome);
    log.add_points(t, t + 3600, 2.0, &Rome);
    let (dec31, jan1) = (nd(2026, 12, 31), nd(2027, 1, 1));
    // 31/12/2026 è giovedì, 1/1/2027 venerdì: stessa settimana (lunedì 28/12)
    assert_eq!(monday(dec31), nd(2026, 12, 28));
    assert_eq!(monday(jan1), nd(2026, 12, 28));
    assert_eq!(log.week(jan1), 3600);
    assert_eq!(log.week(dec31), 3600, "la settimana conta anche i giorni dopo `day`");
    assert_eq!(log.month(jan1), 1800);
    assert_eq!(log.month(dec31), 1800);
    let p = log.points(jan1);
    assert_eq!(p[0], 3600.0);
    assert_eq!(p[1], 7200.0);
    assert_eq!(p[2], 3600.0);
    assert_eq!(p[3], 7200.0);
    // al 31/12 la settimana per i punti NON vede l'1/1 (filtra d <= day), il registro in secondi sì
    let q = log.points(dec31);
    assert_eq!(q[1], 3600.0);
    assert_eq!(q[3], 7200.0, "il totale somma tutto, anche il futuro");
}

#[test]
fn week_and_month_ranges_with_string_keys_across_years() {
    let mut log = StudyLog::default();
    for (d, s) in [(nd(2026, 12, 1), 10u64), (nd(2026, 12, 31), 20), (nd(2027, 1, 1), 40), (nd(2027, 1, 31), 80)] {
        log.add(d, s);
        log.pts.insert(key(d), s as f64);
    }
    assert_eq!(log.month(nd(2027, 1, 15)), 40);
    assert_eq!(log.month(nd(2027, 1, 31)), 120);
    assert_eq!(log.month(nd(2026, 12, 31)), 30);
    assert_eq!(log.points(nd(2027, 1, 31))[2], 120.0);
    assert_eq!(log.hist(nd(2027, 1, 1))[1], 20);
    assert_eq!(log.hist(nd(2027, 1, 1))[31], 10);
    assert_eq!(log.hist(nd(2027, 1, 1)).len(), HIST_DAYS);
}

#[test]
fn points_with_negative_day_sum_algebraically() {
    let mut log = StudyLog::default();
    log.pts.insert(key(nd(2026, 11, 9)), 100.0);
    log.pts.insert(key(nd(2026, 11, 10)), -25.0);
    let p = log.points(nd(2026, 11, 10));
    assert_eq!(p, [-25.0, 75.0, 75.0, 75.0]);
}

#[test]
fn empty_log_is_all_zero() {
    let log = StudyLog::default();
    let d = nd(2026, 11, 10);
    assert_eq!(log.points(d), [0.0; 4]);
    assert_eq!((log.day(d), log.week(d), log.month(d), log.total()), (0, 0, 0, 0));
    assert!(log.what(d).is_empty() && log.pits(d).is_empty());
}

// ---------- sub_span ----------

#[test]
fn sub_span_on_missing_day_creates_nothing() {
    let mut log = StudyLog::default();
    let t = rome(2026, 11, 12, 10, 0);
    log.sub_span(t, t + 3600, 2.0, &Rome);
    assert!(log.days.is_empty() && log.pts.is_empty() && log.what.is_empty());
}

#[test]
fn sub_span_cannot_make_seconds_negative() {
    let mut log = StudyLog::default();
    let t = rome(2026, 11, 12, 10, 0);
    log.add_span(t, t + 60, "x", &Rome);
    log.add_points(t, t + 60, 1.0, &Rome);
    log.sub_span(t, t + 3600, 1.0, &Rome);
    assert_eq!(log.total(), 0);
    assert!(log.points(nd(2026, 11, 12))[0] >= 0.0);
}

#[test]
fn sub_span_on_negative_points_day_keeps_subtracting() {
    // dopo una concentrazione interrotta un dispositivo ha punti negativi (-50); se poi cede un
    // tratto sovrapposto di 10 s ×1, deve restare -60, non risalire a 0
    let mut log = StudyLog::default();
    let t = rome(2026, 11, 12, 10, 0);
    let k = key(nd(2026, 11, 12));
    log.days.insert(k.clone(), 100);
    log.pts.insert(k.clone(), -50.0);
    log.sub_span(t, t + 10, 1.0, &Rome);
    assert_eq!(log.pts[&k], -60.0);
}

#[test]
fn sub_span_does_not_leave_zero_second_activities() {
    let mut log = StudyLog::default();
    let t = rome(2026, 11, 12, 10, 0);
    log.add_span(t, t + 60, "Quiz", &Rome);
    log.sub_span(t, t + 60, 1.0, &Rome);
    assert!(log.what(nd(2026, 11, 12)).is_empty(), "{:?}", log.what(nd(2026, 11, 12)));
}

// ---------- own / set_other / combined ----------

fn study(log: &mut StudyLog, t: i64, secs: i64, mult: f64) {
    log.add_span(t, t + secs, "Quiz", &Rome);
    log.add_points(t, t + secs, mult, &Rome);
}

#[test]
fn own_leaves_out_others_and_pits_and_combined_does_not_change_self() {
    let t = rome(2026, 11, 12, 10, 0);
    let day = nd(2026, 11, 12);
    let mut a = StudyLog::default();
    study(&mut a, t, 600, 1.0);
    a.add_pit(day, 30);
    let mut b = StudyLog::default();
    study(&mut b, t + 1000, 300, 2.0);
    b.add_pit(day, 99);
    a.set_other("b", b.own());
    let own = a.own();
    assert_eq!(own.days[&key(day)], 600);
    let c = a.combined();
    assert_eq!(c.day(day), 900);
    assert_eq!(c.points(day)[0], 600.0 + 600.0);
    assert_eq!(c.pits(day), vec![30], "i pit stop sono solo di questo dispositivo");
    assert!(c.others.is_empty() && c.focus.is_none());
    // a non è cambiato e combined è idempotente
    assert_eq!(a.day(day), 600);
    assert_eq!(a.combined().day(day), 900);
    assert_eq!(c.combined().day(day), 900);
}

#[test]
fn set_other_rules() {
    let mut a = StudyLog::default();
    let mut b = StudyLog::default();
    study(&mut b, rome(2026, 11, 12, 10, 0), 600, 1.0);
    assert!(!a.set_other("", b.own()), "id vuoto ignorato");
    assert!(a.others.is_empty());
    assert!(a.set_other("b", b.own()));
    assert!(!a.set_other("b", b.own()), "uguale: nessun cambiamento");
    // un registro vuoto sostituisce quello pieno (è lui a sapere quanto ha studiato)
    assert!(a.set_other("b", DevLog::default()));
    assert_eq!(a.combined().total(), 0);
}

#[test]
fn set_other_stale_log_replaces_newer_one_documented() {
    // DevLog non ha versione: un registro vecchio arrivato dopo (messaggi fuori ordine) fa
    // tornare indietro i totali. Comportamento attuale, qui fissato.
    let t = rome(2026, 11, 12, 10, 0);
    let day = nd(2026, 11, 12);
    let mut b = StudyLog::default();
    study(&mut b, t, 600, 1.0);
    let old = b.own();
    study(&mut b, t + 700, 600, 1.0);
    let new = b.own();
    let mut a = StudyLog::default();
    a.set_other("b", new);
    assert_eq!(a.combined().day(day), 1200);
    a.set_other("b", old);
    assert_eq!(a.combined().day(day), 600);
}

#[test]
fn combined_with_many_devices_and_merged_maps() {
    let t = rome(2026, 11, 12, 10, 0);
    let day = nd(2026, 11, 12);
    let mut a = StudyLog::default();
    a.debuff_until = 50;
    for i in 0..16 {
        let mut o = StudyLog::default();
        study(&mut o, t + i * 200, 100, 1.5);
        o.debuff_until = i * 7;
        o.focus_broken = 1000 + i;
        a.set_other(&format!("dev{i:02}"), o.own());
    }
    let c = a.combined();
    assert_eq!(c.day(day), 1600);
    assert!((c.points(day)[0] - 16.0 * 150.0).abs() < 1e-9);
    assert_eq!(c.what(day), vec![("Quiz".to_string(), 1600)]);
    assert_eq!(c.debuff_until, 105);
    assert_eq!(c.focus_broken, 1015);
    assert_eq!(c.others.len(), 0);
}

#[test]
fn same_span_counted_by_two_devices_is_fixed_by_sub_span_on_the_one_that_yields() {
    let t = rome(2026, 11, 12, 23, 50);
    let day = nd(2026, 11, 12);
    // A studia 20 min a cavallo di mezzanotte; B è partito dopo e ha contato 12 min in comune
    let mut a = StudyLog::default();
    study(&mut a, t, 1200, 2.0);
    let mut b = StudyLog::default();
    study(&mut b, t + 120, 720, 2.0);
    a.set_other("b", b.own());
    assert_eq!(a.combined().total(), 1920, "doppio conteggio finché B non cede");
    b.sub_span(t + 120, t + 840, 2.0, &Rome);
    a.set_other("b", b.own());
    assert_eq!(a.combined().total(), 1200);
    assert_eq!(a.combined().day(day), 600);
    assert_eq!(a.combined().day(day + Duration::days(1)), 600);
    let pts: f64 = a.combined().pts.values().sum();
    assert!((pts - 2400.0).abs() < 1e-6);
}

// ---------- concentrazione interrotta e punti negativi ----------

#[test]
fn focus_break_below_zero_on_one_device_sums_back_correctly() {
    let now = utc(2026, 11, 12, 12, 0);
    let k = key(Clock::new(now, &Rome).today);
    let mut b = StudyLog::default();
    b.pts.insert(k.clone(), 100.0);
    let mut a = StudyLog::default();
    a.set_other("b", b.own());
    a.focus_begin(now - 1800, now + 1800, 0.0);
    a.focus_alive(now);
    let lost = a.focus_break(now, 100.0, &Rome);
    assert_eq!(lost, 25.0);
    assert_eq!(a.pts[&k], -25.0, "il taglio sta sul dispositivo che interrompe, sotto zero");
    assert_eq!(a.combined().pts[&k], 75.0);
    assert_eq!(a.own().pts[&k], -25.0);
    // una seconda interruzione senza blocco non toglie nulla
    assert_eq!(a.focus_break(now + 10, 100.0, &Rome), 0.0);
    assert_eq!(a.combined().pts[&k], 75.0);
}

#[test]
fn focus_break_cap_is_all_devices_today_never_negative_total() {
    let now = utc(2026, 11, 12, 12, 0);
    let k = key(Clock::new(now, &Rome).today);
    let mut a = StudyLog::default();
    a.pts.insert(k.clone(), -40.0);
    a.focus_begin(now - 1800, now + 1800, 0.0);
    a.focus_alive(now);
    // oggi di tutti è negativo: niente da togliere, ma il malus c'è
    assert_eq!(a.focus_break(now, 1000.0, &Rome), 0.0);
    assert_eq!(a.pts[&k], -40.0);
    assert_eq!(a.debuff_until, now + DEBUFF_SECS);
    assert_eq!(a.focus_broken, now);
}

#[test]
fn break_penalty_edges() {
    let b = FocusBlock { start: 1000, until: 1000, pts0: 10.0, alive: 1000, ..Default::default() };
    assert_eq!(break_penalty(&b, 1000, 110.0), 0.0, "blocco di durata zero");
    let b = FocusBlock { start: 0, until: 100, pts0: 50.0, alive: 0, ..Default::default() };
    assert_eq!(break_penalty(&b, 0, 40.0), 0.0, "totale sotto quello iniziale");
    assert_eq!(break_penalty(&b, 0, 250.0), 100.0);
    assert_eq!(break_penalty(&b, 100, 250.0), 0.0);
    assert_eq!(break_penalty(&b, 500, 250.0), 0.0, "oltre la fine");
    assert_eq!(break_penalty(&b, -500, 250.0), 100.0, "prima dell'inizio: tetto alla metà");
}

#[test]
fn focus_break_with_block_start_after_now_does_not_panic() {
    // orologio portato indietro, o blocco ereditato da un dispositivo con l'orologio avanti
    let now = 1_800_000_000;
    let mut a = StudyLog::default();
    a.focus_begin(now + 100, now + 3600, 0.0);
    let r = std::panic::catch_unwind(move || a.focus_break(now, 10.0, &Rome));
    assert!(r.is_ok(), "panic in focus_break");
}

#[test]
fn focus_done_never_goes_below_what_the_day_has() {
    let now = utc(2026, 11, 12, 12, 0);
    let mut a = StudyLog::default();
    a.focus_begin(now - 600, now + 600, 0.0);
    a.focus_bonus(100.0);
    a.focus_session(now, false);
    a.pts.insert(key(Clock::new(now, &Rome).today), 30.0);
    let lost = a.focus_done(now + 600, &Rome);
    assert_eq!(lost, 30.0);
    assert!(a.points(Clock::new(now, &Rome).today)[0] >= 0.0);
}

// ---------- my_status / live / frozen / combine ----------

#[test]
fn my_status_session_across_midnight_and_new_year() {
    let log = StudyLog::default();
    let now = rome(2027, 1, 1, 0, 10);
    let c = Clock::new(now, &Rome);
    let since = rome(2026, 12, 31, 23, 50);
    let s = my_status("Io", 1, State::Studying, &log, Some(since), &c, false, ONE);
    assert_eq!(s.today, 600);
    assert_eq!(s.month, 600, "il mese riparte il primo");
    assert_eq!(s.week, 1200, "la settimana è ancora quella del 28/12");
    assert_eq!(s.total, 1200);
    assert_eq!(s.pts, [600.0, 1200.0, 600.0, 1200.0]);
    assert_eq!(s.day, "2027-01-01");
}

#[test]
fn my_status_clamps_since_to_six_hours_and_future() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let log = StudyLog::default();
    let s = my_status("Io", 1, State::Studying, &log, Some(now - 20 * 3600), &c, false, ONE);
    assert_eq!(s.total, 6 * 3600);
    let s = my_status("Io", 1, State::Studying, &log, Some(now + 500), &c, false, ONE);
    assert_eq!(s.total, 0);
    assert_eq!(s.today, 0);
}

#[test]
fn my_status_negative_day_points_and_hist_clamp() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut log = StudyLog::default();
    log.pts.insert(key(nd(2026, 11, 12)), -25.0);
    log.pts.insert(key(nd(2026, 11, 11)), -10.0);
    let s = my_status("Io", 1, State::Idle, &log, None, &c, true, ONE);
    assert_eq!(s.pts[0], -25.0);
    let h = s.hist.unwrap();
    assert_eq!(h.pts[0], 0);
    assert_eq!(h.pts[1], 0);
}

fn st(day: &str, at: i64, state: State) -> Status {
    Status { day: day.into(), at, state, mult: 1.0, ..Default::default() }
}

#[test]
fn live_never_goes_backwards_with_future_at_and_ignores_idle() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut s = st("2026-11-12", now + 1000, State::Studying);
    s.today = 100;
    s.total = 500;
    assert_eq!(live(&s, &c), (100, 0, 0, 500));
    s.state = State::Idle;
    s.at = now - 5000;
    assert_eq!(live(&s, &c), (100, 0, 0, 500));
}

#[test]
fn live_studying_status_splits_at_midnight_monday_and_month() {
    // sessione partita a mezzanotte meno 10 min tra domenica 31 gennaio e lunedì 1 febbraio 2027
    let at = rome(2027, 1, 31, 23, 50);
    let now = rome(2027, 2, 1, 0, 20);
    let c = Clock::new(now, &Rome);
    let mut s = st("2027-01-31", at, State::Studying);
    s.today = 7000;
    s.week = 50_000;
    s.month = 90_000;
    s.total = 1_000_000;
    assert_eq!(live(&s, &c), (1200, 1200, 1200, 1_001_800));
    // stesso mese e stessa settimana, giorno dopo: martedì
    let at = rome(2026, 11, 3, 23, 50);
    let c = Clock::new(rome(2026, 11, 4, 0, 20), &Rome);
    let mut s = st("2026-11-03", at, State::Studying);
    s.today = 7000;
    s.week = 50_000;
    s.month = 90_000;
    let (t, w, m, _) = live(&s, &c);
    assert_eq!((t, w, m), (1200, 50_000 + 1800, 90_000 + 1800));
}

#[test]
fn live_with_garbage_day_keeps_only_total() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut s = st("boh", now - 100, State::Studying);
    s.today = 9;
    s.week = 9;
    s.month = 9;
    s.total = 1000;
    assert_eq!(live(&s, &c), (100, 100, 100, 1100));
}

#[test]
fn live_pts_legacy_status_counts_one_point_per_second() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut s = st("2026-11-12", now - 60, State::Studying);
    s.mult = 0.0;
    s.today = 100;
    s.week = 200;
    s.month = 300;
    s.total = 400;
    assert_eq!(live_pts(&s, &c), [160.0, 260.0, 360.0, 460.0]);
}

#[test]
fn live_pts_negative_base_and_multiplier() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut s = st("2026-11-12", now - 100, State::Studying);
    s.mult = 1.5;
    s.pts = [-25.0, 75.0, 75.0, 75.0];
    assert_eq!(live_pts(&s, &c), [125.0, 225.0, 225.0, 225.0]);
}

#[test]
fn frozen_boundaries_online_and_idle() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let s = st("2026-11-12", now - 1000, State::Studying);
    assert!(frozen(&s, now - 179, &c).1);
    assert!(!frozen(&s, now - 180, &c).1);
    let i = st("2026-11-12", now - 1000, State::Idle);
    assert!(frozen(&i, now - 44, &c).1);
    assert!(!frozen(&i, now - 45, &c).1);
    // last_seen nel futuro: collegato
    assert!(frozen(&i, now + 10_000, &c).1);
}

#[test]
fn frozen_studying_device_stops_counting_at_last_seen() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut s = st("2026-11-12", now - 3600, State::Studying);
    s.today = 100;
    s.total = 100;
    s.pts = [100.0; 4];
    let (f, on) = frozen(&s, now - 3000, &c);
    assert!(!on);
    assert_eq!(f.state, State::Idle);
    assert_eq!(f.today, 700);
    assert_eq!(f.pts[0], 700.0);
}

#[test]
fn frozen_across_midnight_resets_today() {
    // spento alle 23:50, riguardato alle 12:00 del giorno dopo
    let seen = rome(2026, 11, 12, 23, 50);
    let now = rome(2026, 11, 13, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut s = st("2026-11-12", seen - 100, State::Studying);
    s.today = 500;
    s.week = 900;
    s.month = 2000;
    s.total = 5000;
    let (f, on) = frozen(&s, seen, &c);
    assert!(!on);
    assert_eq!((f.today, f.week, f.month, f.total), (0, 900 + 100, 2000 + 100, 5100));
}

#[test]
fn frozen_does_not_carry_yesterdays_pits_into_today() {
    let now = rome(2026, 11, 13, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut s = st("2026-11-12", rome(2026, 11, 12, 22, 0), State::Idle);
    s.pits = vec![30, 40];
    let (f, _) = frozen(&s, rome(2026, 11, 12, 22, 0), &c);
    assert_eq!(f.day, "2026-11-13");
    assert!(f.pits.is_empty(), "pit stop di ieri contati come di oggi: {:?}", f.pits);
}

#[test]
fn combine_sums_devices_and_ignores_stale_days() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut a = st("2026-11-12", now - 10, State::Studying);
    a.today = 100;
    a.week = 300;
    a.month = 900;
    a.total = 2000;
    a.pts = [100.0, 300.0, 900.0, 2000.0];
    a.pits = vec![20];
    let mut b = st("2026-11-11", now - 10, State::Idle);
    b.today = 77;
    b.week = 300;
    b.month = 900;
    b.total = 1000;
    b.pts = [77.0, 300.0, 900.0, 1000.0];
    b.pits = vec![99];
    let (o, on) = combine(&[(a, true), (b, true)], &c);
    assert!(on);
    assert_eq!(o.state, State::Studying);
    assert_eq!(o.today, 110, "il 'today' di ieri non conta, ma la settimana sì");
    assert_eq!(o.week, 610);
    assert_eq!(o.month, 1810);
    assert_eq!(o.total, 3010);
    assert_eq!(o.pits, vec![20], "pit stop solo del giorno di oggi");
    assert_eq!(o.day, "2026-11-12");
    assert_eq!(o.at, now);
}

#[test]
fn combine_empty_and_single_idle() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let (o, on) = combine(&[], &c);
    assert!(!on && o == Status::default());
    let (o, on) = combine(&[(st("2026-11-12", now, State::Idle), false)], &c);
    assert!(!on);
    assert_eq!(o.mult, 1.0);
    assert_eq!(o.state, State::Idle);
    assert!(o.hist.is_none());
}

#[test]
fn combine_many_devices_one_studying_one_pause() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut devs = Vec::new();
    for i in 0..16 {
        let mut s = st("2026-11-12", now - i, State::Idle);
        s.today = 10;
        s.pts = [10.0; 4];
        s.chute_until = i * 100;
        devs.push((s, true));
    }
    devs[3].0.state = State::Pause;
    devs[3].0.pit_since = now - 40;
    devs[9].0.state = State::Studying;
    devs[9].0.mult = 2.0;
    let (o, _) = combine(&devs, &c);
    assert_eq!(o.state, State::Studying);
    assert_eq!(o.pit_since, 0, "chi studia prevale sui box");
    assert_eq!(o.mult, 2.0);
    assert_eq!(o.chute_until, 1500);
    assert_eq!(o.today, 169);
}

#[test]
fn combine_hist_aligns_devices_on_different_days() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut a = st("2026-11-12", now, State::Idle);
    a.hist =
        Some(Hist { day: "2026-11-12".into(), secs: vec![10, 20, 30], what: vec![], pts: vec![1, 2, 3], neg: vec![] });
    let mut b = st("2026-11-11", now - 90_000, State::Idle);
    // hist di ieri: [0] = ieri; allineato su oggi diventa [1]
    b.hist = Some(Hist { day: "2026-11-11".into(), secs: vec![100, 200], what: vec![], pts: vec![], neg: vec![] });
    let mut d = st("2026-11-14", now, State::Idle);
    // dispositivo con l'orologio avanti di 2 giorni: i suoi giorni slittano
    d.hist = Some(Hist { day: "2026-11-14".into(), secs: vec![1, 2, 3, 4, 5], what: vec![], pts: vec![], neg: vec![] });
    let (o, _) = combine(&[(a, true), (b, true), (d, true)], &c);
    let h = o.hist.unwrap();
    assert_eq!(&h.secs[..4], &[10 + 0 + 3, 20 + 100 + 4, 30 + 200 + 5, 0]);
    // senza `pts` si usano i secondi (un punto al secondo)
    assert_eq!(&h.pts[..3], &[1 + 0 + 3, 2 + 100 + 4, 3 + 200 + 5]);
}

#[test]
fn combine_hist_points_keep_a_negative_day_of_one_device() {
    // A ha +100 ieri, B -25 ieri (concentrazione interrotta): in tutto 75
    let ieri = nd(2026, 11, 11);
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut a = StudyLog::default();
    a.pts.insert(key(ieri), 100.0);
    let mut b = StudyLog::default();
    b.pts.insert(key(ieri), -25.0);
    let sa = my_status("A", 1, State::Idle, &a, None, &c, true, ONE);
    let sb = my_status("B", 1, State::Idle, &b, None, &c, true, ONE);
    let (o, _) = combine(&[(sa, true), (sb, true)], &c);
    assert_eq!(o.hist.unwrap().pts[1], 75);
}

#[test]
fn combine_huge_remote_numbers_do_not_overflow() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mk = || {
        let mut s = st("2026-11-12", now - 10, State::Studying);
        s.today = u64::MAX;
        s.hist = Some(Hist { day: "2026-11-12".into(), secs: vec![u32::MAX], what: vec![], pts: vec![], neg: vec![] });
        s
    };
    let r = std::panic::catch_unwind(|| combine(&[(mk(), true), (mk(), true)], &c));
    assert!(r.is_ok(), "overflow aritmetico");
}

// ---------- scarto degli orologi tra dispositivi ----------

#[test]
fn skew_is_estimated_clamped_and_applied_to_local_instants() {
    let now = 1_800_000_000;
    let mut m = Member::default();
    let mk = |at: i64| Status { at, since: at - 60, pit_since: at - 10, state: State::Studying, ..Default::default() };
    // dispositivo con l'orologio indietro di 100 s
    m.update("d", mk(now - 100), now);
    assert_eq!(m.devices["d"].skew, 100);
    let l = m.devices["d"].local();
    assert_eq!((l.at, l.since, l.pit_since), (now, now - 60, now - 10));
    // entro 2 s il valore non balla
    m.update("d", mk(now + 1 - 100), now + 1);
    assert_eq!(m.devices["d"].skew, 100);
    // sale a piccoli passi
    m.update("d", mk(now + 10 - 150), now + 10);
    assert_eq!(m.devices["d"].skew, 103);
    // scende subito
    m.update("d", mk(now + 20 - 50), now + 20);
    assert_eq!(m.devices["d"].skew, 50);
    // oltre i 5 minuti: tagliato
    m.update("e", mk(now - 4000), now);
    assert_eq!(m.devices["e"].skew, MAX_INFO_SKEW);
    m.update("f", mk(now + 4000), now);
    assert_eq!(m.devices["f"].skew, -MAX_INFO_SKEW);
    // at = 0: nessuno scarto
    m.update("g", Status::default(), now);
    assert_eq!(m.devices["g"].skew, 0);
}

#[test]
fn skewed_device_does_not_double_count_after_local() {
    // un dispositivo con l'orologio avanti di 120 s e uno corretto: combine non conta il futuro
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut m = Member::default();
    let mut s = st("2026-11-12", now + 120, State::Studying);
    s.today = 50;
    s.total = 50;
    m.update("d", s, now);
    let (o, _) = combine(&m.device_list(&c), &c);
    assert_eq!(o.today, 50);
    // dopo 30 s ancora: +30, non +150
    let c2 = Clock::new(now + 30, &Rome);
    let (o, _) = combine(&m.device_list(&c2), &c2);
    assert_eq!(o.today, 80);
}

#[test]
fn member_update_keeps_hist_between_states() {
    let now = 1_800_000_000;
    let mut m = Member::default();
    let h = Hist { day: "2026-11-12".into(), secs: vec![5], what: vec![], pts: vec![], neg: vec![] };
    m.update("d", Status { at: now, hist: Some(h.clone()), ..Default::default() }, now);
    m.update("d", Status { at: now + 5, ..Default::default() }, now + 5);
    assert_eq!(m.devices["d"].status.hist, Some(h));
}

// ---------- mappa di calore e classifica del giorno ----------

#[test]
fn hist_realignment_edges() {
    let h = Hist {
        day: "2026-12-31".into(),
        secs: vec![1, 2, 3],
        what: vec![vec![("A".into(), 9)]],
        pts: vec![],
        neg: vec![],
    };
    // oggi = 1/1/2027: il vecchio [0] diventa [1]
    let v = h.on(nd(2027, 1, 1));
    assert_eq!((v[0], v[1], v[2], v[3]), (0, 1, 2, 3));
    assert_eq!(v.len(), HIST_DAYS);
    // oggi un giorno prima (orologio indietro): l'indice 0 è il 30/12... cioè secs[1]
    let v = h.on(nd(2026, 12, 30));
    assert_eq!((v[0], v[1]), (2, 3));
    // troppo vecchia: tutto zero
    assert!(h.on(nd(2027, 6, 1)).iter().all(|x| *x == 0));
    // giorno illegibile
    let bad = Hist { day: "x".into(), ..h.clone() };
    assert!(bad.on(nd(2027, 1, 1)).iter().all(|x| *x == 0));
    assert!(bad.what_on(nd(2027, 1, 1), 1).is_empty());
    assert_eq!(h.what_on(nd(2027, 1, 1), 1), vec![("A".to_string(), 9)]);
    assert!(h.what_on(nd(2027, 1, 1), 0).is_empty());
    // pts mancanti: un punto al secondo; pts più corti dei secondi: zero oltre
    let p = Hist { pts: vec![7], ..h.clone() };
    assert_eq!(&p.pts_on(nd(2026, 12, 31))[..3], &[7, 0, 0]);
    assert_eq!(&h.pts_on(nd(2026, 12, 31))[..3], &[1, 2, 3]);
}

fn with_hist(name: &str, today: &str, pts: Vec<u32>, secs: Vec<u32>) -> Status {
    Status {
        name: name.into(),
        day: today.into(),
        mult: 1.0,
        hist: Some(Hist { day: today.into(), secs, what: vec![], pts, neg: vec![] }),
        ..Default::default()
    }
}

#[test]
fn day_standings_ties_missing_data_and_range() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let anna = with_hist("Anna", "2026-11-12", vec![0, 50, 5], vec![0, 100, 10]);
    let bea = with_hist("Bea", "2026-11-12", vec![0, 50, 5], vec![0, 100, 10]);
    let carlo = with_hist("Carlo", "2026-11-12", vec![0, 50, 5], vec![0, 200, 10]);
    let nessuno = Status { name: "Zeta".into(), ..Default::default() };
    let v = |i| {
        day_standings([("b", &bea), ("a", &anna), ("c", &carlo), ("z", &nessuno)].into_iter(), &c, i)
            .into_iter()
            .map(|(id, _, p, s)| (id, p, s))
            .collect::<Vec<_>>()
    };
    // ieri: pari punti, poi secondi, poi nome
    assert_eq!(v(1), vec![("c", 50.0, 200), ("a", 50.0, 100), ("b", 50.0, 100)]);
    // chi non ha mai mandato la mappa di calore resta fuori dai giorni passati, non da oggi
    assert_eq!(v(0).len(), 4);
    // oltre la mappa: a zero, ma ci sono (ordine per nome)
    let far = v(HIST_DAYS + 5);
    assert_eq!(far.len(), 3);
    assert!(far.iter().all(|x| x.1 == 0.0 && x.2 == 0));
    assert_eq!(far[0].0, "a");
}

#[test]
fn day_standings_today_uses_live_points_and_handles_negative() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mut neg = Status { name: "Neg".into(), day: "2026-11-12".into(), at: now, mult: 1.0, ..Default::default() };
    neg.pts = [-25.0, 0.0, 0.0, 0.0];
    let zero = Status { name: "Zero".into(), day: "2026-11-12".into(), at: now, mult: 1.0, ..Default::default() };
    let v = day_standings([("n", &neg), ("z", &zero)].into_iter(), &c, 0);
    assert_eq!(v[0].0, "z", "chi è sotto zero resta dietro");
    assert_eq!(v[1].2, 0.0, "ma mostrato a 0, non negativo");
}

#[test]
fn standings_ties_break_by_seconds_then_name() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let mk = |n: &str, today: u64| Status {
        name: n.into(),
        day: "2026-11-12".into(),
        at: now,
        mult: 1.0,
        today,
        pts: [10.0; 4],
        ..Default::default()
    };
    let (a, b, d) = (mk("B", 5), mk("A", 5), mk("C", 9));
    let v = standings([("1", &a), ("2", &b), ("3", &d)].into_iter(), &c, Period::Today);
    assert_eq!(v.iter().map(|x| x.0).collect::<Vec<_>>(), ["3", "2", "1"]);
}

// ---------- serializzazione ----------

#[test]
fn study_log_json_roundtrip_with_negative_points_and_old_format() {
    let mut a = StudyLog::default();
    a.pts.insert("2026-11-12".into(), -25.0);
    a.set_other("b", DevLog { pts: [("2026-11-12".to_string(), 100.0)].into(), ..Default::default() });
    let j = serde_json::to_string(&a).unwrap();
    let back: StudyLog = serde_json::from_str(&j).unwrap();
    assert_eq!(back.pts["2026-11-12"], -25.0);
    assert_eq!(back.combined().pts["2026-11-12"], 75.0);
    // formato vecchio: solo giorni
    let old: StudyLog = serde_json::from_str(r#"{"days":{"2026-11-12":60}}"#).unwrap();
    assert_eq!(old.day(nd(2026, 11, 12)), 60);
    assert!(old.others.is_empty());
}

#[test]
fn load_gives_old_days_one_point_per_second_but_not_on_other_devices() {
    // nel registro locale i giorni senza punti valgono un punto al secondo (load); nei registri
    // degli altri dispositivi (DevLog) no: lo fa il loro dispositivo prima di mandarli
    let dir = std::env::temp_dir().join(format!("edge_log_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("study_log.json"),
        r#"{"days":{"2026-11-12":60,"2026-11-13":30},"pts":{"2026-11-13":99.0}}"#,
    )
    .unwrap();
    let log = StudyLog::load(&dir);
    assert_eq!(log.pts["2026-11-12"], 60.0);
    assert_eq!(log.pts["2026-11-13"], 99.0);
    let _ = std::fs::remove_dir_all(&dir);
    let mut a = StudyLog::default();
    a.set_other("b", DevLog { days: [("2026-11-12".to_string(), 60)].into(), ..Default::default() });
    assert_eq!(a.combined().points(nd(2026, 11, 12))[0], 0.0);
    assert_eq!(a.combined().day(nd(2026, 11, 12)), 60);
}

// ---------- gruppo ----------

#[test]
fn group_status_in_rejects_future_clock_and_old_status() {
    let now = 1_800_000_000;
    let mut g = Group::default();
    let mk = |at: i64, total: u64| Status { name: "A".into(), uid: "u".into(), at, total, ..Default::default() };
    g.status_in("d1", mk(now + MAX_INFO_SKEW + 1, 1), now);
    assert!(g.members.is_empty(), "troppo nel futuro");
    g.status_in("d0", mk(now + MAX_INFO_SKEW, 2), now);
    assert_eq!(g.members["u"].devices["d0"].status.total, 2);
    g.status_in("d1", mk(now + 10, 3), now + 10);
    g.status_in("d1", mk(now + 5, 4), now + 11);
    assert_eq!(g.members["u"].devices["d1"].status.total, 3, "uno stato più vecchio non annulla il nuovo");
    // due dispositivi dello stesso utente, stessi secondi sullo stesso tratto: il gruppo li somma
    g.status_in("d2", mk(now + 12, 100), now + 12);
    assert_eq!(g.members["u"].devices.len(), 3);
}

// ---------- scarto degli orologi al millesimo ----------

#[test]
fn skew_lowers_at_once_and_never_sticks_one_second_off() {
    // stesso orologio, ritardo di 300 ms: il primo stato arriva a cavallo del secondo e la stima
    // al secondo intero sarebbe rimasta 1 s (punti sempre indietro di un secondo)
    let t = 1_800_000_000i64;
    let mut m = Member::default();
    let mk = |ms: i64| Status { at: ms.div_euclid(1000), at_ms: ms, state: State::Studying, ..Default::default() };
    m.update_ms("d", mk(t * 1000 + 900), t * 1000 + 1200);
    assert_eq!((m.devices["d"].skew, m.devices["d"].skew_ms), (0, 300));
    // un ritardo più basso vale subito, anche se di meno di 2 s
    m.update_ms("d", mk(t * 1000 + 10_100), t * 1000 + 10_180);
    assert_eq!(m.devices["d"].skew_ms, 80);
    // un ritardo più alto (rete lenta per un momento) non la sposta
    m.update_ms("d", mk(t * 1000 + 20_100), t * 1000 + 21_500);
    assert_eq!(m.devices["d"].skew_ms, 80);
}

#[test]
fn sub_second_skew_corrects_live_points() {
    // il suo orologio è 1,4 s indietro: arrotondato a 1 s, gli 0,4 s restanti valgono 0,4 × 2 punti
    let t = 1_800_000_000i64;
    let mut m = Member::default();
    let s = Status {
        at: t,
        at_ms: t * 1000,
        state: State::Studying,
        mult: 2.0,
        pts: [100.0, 100.0, 100.0, 100.0],
        day: "2027-01-15".into(),
        ..Default::default()
    };
    m.update_ms("d", s, t * 1000 + 1400);
    let d = &m.devices["d"];
    assert_eq!((d.skew, d.skew_ms), (1, 1400));
    let l = d.local();
    assert_eq!(l.at, t + 1);
    // gli 0,4 s in più contati dall'istante arrotondato si tolgono: adesso (1,4 s dopo il suo
    // stato, appena arrivato) i punti sono esattamente i suoi
    assert!((l.pts[3] - (100.0 - 0.4 * 2.0)).abs() < 1e-9, "{}", l.pts[3]);
    let c = Clock::new(t + 1, &chrono::Utc);
    assert!((advance_pts(&l, t + 1, &c)[3] + 0.4 * 2.0 - 100.0).abs() < 1e-9);
    // ai box non si muove niente
    let mut p = d.clone();
    p.status.state = State::Pause;
    assert_eq!(p.local().pts[3], 100.0);
}

#[test]
fn at_ms_outside_its_second_is_ignored() {
    let t = 1_800_000_000i64;
    let mut g = Group::default();
    let s = Status { uid: "u".into(), at: t, at_ms: (t + 50) * 1000, ..Default::default() };
    g.status_in_ms("d", s, t * 1000 + 200);
    let d = &g.members["u"].devices["d"];
    assert_eq!(d.status.at_ms, 0);
    // stimato dal secondo intero
    assert_eq!(d.skew_ms, 200);
}

#[test]
fn old_saved_skew_in_seconds_is_kept() {
    // stato salvato da una versione precedente: solo `skew` in secondi
    let t = 1_800_000_000i64;
    let mut m = Member::default();
    m.devices.insert(
        "d".into(),
        DevStatus {
            status: Status { at: t - 100, ..Default::default() },
            last_seen: t,
            from_card: false,
            skew: 100,
            skew_ms: 0,
        },
    );
    m.update_ms("d", Status { at: t + 10 - 100, ..Default::default() }, (t + 10) * 1000 + 500);
    assert_eq!(m.devices["d"].skew, 100);
}

#[test]
fn points_at_arrival_are_the_senders_for_any_offset() {
    // all'istante in cui arriva, lo stato vale i punti che aveva quando è partito (né più né meno),
    // e un secondo dopo vale un secondo di più: per scarti positivi, negativi e da versioni
    // senza millesimi
    let t = 1_800_000_000i64;
    let tz = chrono::FixedOffset::east_opt(3600).unwrap();
    for (at_ms, now_ms) in [
        (t * 1000 + 250, t * 1000 + 250 + 1600),
        (t * 1000 + 900, t * 1000 + 900 - 1400),
        (t * 1000 + 100, t * 1000 + 100 + 2999),
        (0, t * 1000 + 900),
    ] {
        let s = Status {
            at: t,
            at_ms,
            state: State::Studying,
            mult: 2.5,
            pts: [500.0; 4],
            day: Clock::new(t, &tz).today.format("%Y-%m-%d").to_string(),
            ..Default::default()
        };
        let mut m = Member::default();
        m.update_ms("d", s, now_ms);
        let shown = |ms: i64| {
            let c = Clock::new(ms.div_euclid(1000), &tz);
            let (st, _) = combine(&m.device_list(&c), &c);
            live_pts(&st, &c)[3] + ms.rem_euclid(1000) as f64 / 1000.0 * 2.5
        };
        // i suoi punti valgono per il secondo `at`: quando è partito ne aveva in più quanto i
        // millesimi passati da allora (senza millesimi: partito all'inizio del secondo)
        let sent = 500.0 + if at_ms > 0 { (at_ms - t * 1000) as f64 / 1000.0 * 2.5 } else { 0.0 };
        assert!((shown(now_ms) - sent).abs() < 1e-6, "{at_ms} {now_ms}: {}", shown(now_ms));
        assert!((shown(now_ms + 1000) - sent - 2.5).abs() < 1e-6, "{at_ms} {now_ms}: {}", shown(now_ms + 1000));
    }
}

#[test]
fn repeated_card_keeps_the_live_skew_estimate() {
    // stima fatta con gli stati dal vivo (ritardo minimo 80 ms); arriva una sua scheda ripetuta
    // più recente, poi uno stato in ritardo di 500 ms: la stima resta 80 ms
    let t = 1_800_000_000i64;
    let mut g = Group::default();
    let mk = |ms: i64| Status {
        uid: "u".into(),
        at: ms.div_euclid(1000),
        at_ms: ms,
        state: State::Studying,
        ..Default::default()
    };
    g.status_in_ms("d", mk(t * 1000 + 100), t * 1000 + 180);
    assert_eq!(g.members["u"].devices["d"].skew_ms, 80);
    let card = Card { dev: "d".into(), status: mk((t + 20) * 1000), seen: t + 20 };
    assert!(g.card_in(card, t + 21));
    assert!(g.members["u"].devices["d"].from_card);
    g.status_in_ms("d", mk((t + 30) * 1000 + 100), (t + 30) * 1000 + 600);
    let d = &g.members["u"].devices["d"];
    assert!(!d.from_card);
    assert_eq!(d.skew_ms, 80);
    // visto solo per schede: la prima misura dal vivo vale subito, anche se lontana
    let mut g = Group::default();
    let card = Card { dev: "e".into(), status: Status { uid: "v".into(), at: t - 200, ..Default::default() }, seen: t };
    assert!(g.card_in(card, t));
    g.status_in_ms("e", Status { uid: "v".into(), at: t - 100, ..Default::default() }, t * 1000);
    assert_eq!(g.members["v"].devices["e"].skew, 100);
}

// ---------- sessione che cede a quella di un altro proprio dispositivo ----------

#[test]
fn sess_undo_removes_exactly_the_session_with_pits_mults_and_midnight() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 22, 0);
    let mut log = StudyLog::default();
    // studio da solo prima della sessione: resta
    log.add_span(t0, t0 + 1200, "Quiz", &tz);
    log.add_points(t0, t0 + 1200, 1.0, &tz);
    let before = log.clone();
    let s0 = t0 + 1800;
    log.sess_begin(s0);
    log.focus_begin(s0, s0 + 7200, 0.0);
    // tratto a ×2 (concentrazione), pit stop di 20 min (niente nel registro), tratto a ×1,3
    // che passa la mezzanotte
    log.add_seg(s0, s0 + 600, "Libro", 2.0, 600.0, &tz);
    let s1 = s0 + 600 + 1200;
    log.add_seg(s1, s1 + 2400, "Quiz", 1.3, 0.0, &tz);
    log.add_seg(s1 + 2400, s1 + 4800, "Quiz", 1.3, 0.0, &tz);
    assert_eq!(log.sess.as_ref().unwrap().segs.len(), 2, "tratti uguali uniti");
    assert!(log.days.len() == 2, "la sessione passa la mezzanotte");
    // un'altra sessione non c'entra
    assert!(!log.sess_undo(s0 + 1, &tz));
    assert!(log.sess_undo(s0, &tz));
    assert_eq!(log.days, before.days);
    assert_eq!(log.what, before.what);
    assert_eq!(log.pts.len(), before.pts.len());
    for (k, v) in &before.pts {
        assert!((log.pts[k] - v).abs() < 1e-6, "{k}: {} invece di {v}", log.pts[k]);
    }
    assert_eq!(log.focus.as_ref().unwrap().bonus, 0.0);
    assert!(log.sess.is_none());
    // già tolta: niente di più
    assert!(!log.sess_undo(s0, &tz));
}

#[test]
fn sess_ledger_survives_save_and_only_spans_go_to_own_devices() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 10, 0);
    let mut log = StudyLog::default();
    log.sess_begin(t0);
    log.add_seg(t0, t0 + 100, "Quiz", 1.5, 0.0, &tz);
    let back: StudyLog = serde_json::from_str(&serde_json::to_string(&log).unwrap()).unwrap();
    assert_eq!(back.sess, log.sess);
    assert!(log.own().sessions.is_empty(), "la sessione aperta si vede dallo stato");
    let mut done = back.clone();
    done.sess_end(t0 + 200);
    assert!(!serde_json::to_string(&done).unwrap().contains("\"sess\""));
    assert_eq!(done.days, log.days);
    assert_eq!(done.own().sessions, vec![(t0, t0 + 200)]);
    let dev = serde_json::to_string(&done.own()).unwrap();
    assert!(!dev.contains("segs"), "i tratti restano qui");
    // le sessioni vecchie si dimenticano
    done.sess_begin(t0 + SESS_KEEP_SECS + 500);
    done.sess_end(t0 + SESS_KEEP_SECS + 600);
    assert!(done.own().sessions.is_empty(), "sessione senza tratti, la vecchia dimenticata");
}

#[test]
fn overlap_undo_keeps_shared_time_once_and_only_on_the_later_session() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 15, 0);
    // il telefono (B), senza rete: da solo prima, poi una sessione da t0+600 a t0+2400 con un
    // pit stop; il computer (A) era in pista da t0+300 a t0+1500
    let mut b = StudyLog::default();
    b.add_span(t0 - 900, t0 - 300, "Quiz", &tz);
    b.add_points(t0 - 900, t0 - 300, 1.0, &tz);
    b.sess_begin(t0 + 600);
    b.add_seg(t0 + 600, t0 + 1200, "Quiz", 2.0, 0.0, &tz);
    b.add_seg(t0 + 1500, t0 + 2400, "Libro", 1.0, 0.0, &tz);
    b.sess_end(t0 + 2400);
    let day = key(nd(2026, 11, 12));
    assert_eq!(b.days[&day], 600 + 600 + 900);
    // la sessione di A è iniziata prima: B toglie t0+600..t0+1500 (studiati: 600 s a ×2)
    assert_eq!(b.overlap_undo("A", "B", t0 + 300, t0 + 1500, &tz), 600);
    assert_eq!(b.days[&day], 600 + 900);
    assert!((b.pts[&day] - (600.0 + 900.0)).abs() < 1e-6);
    // di nuovo (lo stesso registro arriva più volte): niente
    assert_eq!(b.overlap_undo("A", "B", t0 + 300, t0 + 1500, &tz), 0);
    assert_eq!(b.days[&day], 600 + 900);
    // A non toglie niente: la sua sessione è la prima
    let mut a = StudyLog::default();
    a.sess_begin(t0 + 300);
    a.add_seg(t0 + 300, t0 + 1500, "Quiz", 1.0, 0.0, &tz);
    a.sess_end(t0 + 1500);
    assert_eq!(a.overlap_undo("B", "A", t0 + 600, t0 + 2400, &tz), 0);
    assert_eq!(a.days[&day], 1200);
    // stesso istante d'inizio: cede il dispositivo con l'id maggiore
    let mut c = StudyLog::default();
    c.sess_begin(t0);
    c.add_seg(t0, t0 + 100, "Quiz", 1.0, 0.0, &tz);
    assert_eq!(c.overlap_undo("Z", "Y", t0, t0 + 50, &tz), 0);
    assert_eq!(c.overlap_undo("X", "Y", t0, t0 + 50, &tz), 50);
    // sessione ancora aperta qui: tolto il tratto in comune, resta il resto (e poi, se cede
    // tutta, non si toglie due volte)
    assert_eq!(c.days[&day], 50);
    assert!(c.sess_undo(t0, &tz));
    assert!(!c.days.contains_key(&day));
}

#[test]
fn overlap_undo_splits_the_focus_bonus_and_midnight() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 23, 30);
    let mut b = StudyLog::default();
    b.sess_begin(t0);
    b.focus_begin(t0, t0 + 7200, 0.0);
    b.add_seg(t0, t0 + 3600, "Quiz", 2.0, 3600.0, &tz);
    b.sess_end(t0 + 3600);
    // l'altro dispositivo era in pista da prima fino a mezzanotte e mezza
    assert_eq!(b.overlap_undo("A", "B", t0 - 60, t0 + 3600 - 1800, &tz), 1800);
    assert!(!b.days.contains_key(&key(nd(2026, 11, 12))));
    assert_eq!(b.days[&key(nd(2026, 11, 13))], 1800);
    assert!((b.pts[&key(nd(2026, 11, 13))] - 3600.0).abs() < 1e-6);
    assert!((b.focus.as_ref().unwrap().bonus - 1800.0).abs() < 1e-6);
}

#[test]
fn my_status_reports_the_session_part_with_the_open_segment() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 10, 0);
    let mut log = StudyLog::default();
    log.add_span(t0 - 3600, t0 - 3000, "Quiz", &tz);
    log.add_points(t0 - 3600, t0 - 3000, 1.0, &tz);
    log.sess_begin(t0);
    log.add_seg(t0, t0 + 300, "Quiz", 2.0, 0.0, &tz);
    let now = t0 + 400;
    let c = Clock::new(now, &tz);
    let score = crate::score::Score { mult: 2.0, ..ONE };
    let s = my_status("Io", 1, State::Studying, &log, Some(t0 + 300), &c, false, score);
    let p = s.sess.clone().unwrap();
    assert_eq!(p.secs, [400, 400, 400, 400]);
    assert!((p.pts[0] - 800.0).abs() < 1e-6 && (p.pts[3] - 800.0).abs() < 1e-6);
    assert!((s.pts[0] - 1400.0).abs() < 1e-6);
    // ferma: niente parte di sessione
    assert!(my_status("Io", 1, State::Idle, &log, None, &c, false, ONE).sess.is_none());
}

fn own_dev(dev: &str, since: i64, at: i64, state: State, pts: f64, sess: Option<(f64, u64)>) -> Status {
    let mut s = st("2026-11-12", at, state);
    s.dev = dev.into();
    s.since = if state == State::Idle { 0 } else { since };
    s.pts = [pts; 4];
    s.today = pts as u64;
    s.week = pts as u64;
    s.month = pts as u64;
    s.total = pts as u64;
    s.sess = sess.map(|(p, x)| SessPart { pts: [p; 4], secs: [x; 4] });
    s
}

#[test]
fn combine_counts_a_later_own_session_once_until_it_yields() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    // A (madre) in pista da 100 s; B partito dopo, senza rete: 300 punti di cui 90 della sessione
    let a = own_dev("aaa", now - 100, now, State::Studying, 100.0, Some((100.0, 100)));
    let b = own_dev("bbb", now - 60, now - 10, State::Studying, 300.0, Some((90.0, 90)));
    let (out, _) = combine(&[(a.clone(), true), (b.clone(), true)], &c);
    assert!((out.pts[0] - 310.0).abs() < 1e-6, "{}", out.pts[0]);
    assert_eq!(out.today, 310);
    assert_eq!(out.state, State::Studying);
    // in qualunque ordine, e anche visto dal dispositivo che cederà
    let (out2, _) = combine(&[(b.clone(), true), (a.clone(), true)], &c);
    assert!((out2.pts[0] - out.pts[0]).abs() < 1e-9);
    // B ha ceduto: il suo stato ora è senza la sessione, fermo
    let b2 = own_dev("bbb", 0, now, State::Idle, 210.0, None);
    let (out3, _) = combine(&[(a.clone(), true), (b2, true)], &c);
    assert!((out3.pts[0] - 310.0).abs() < 1e-6);
    // B al pit stop (cederà lo stesso): neanche lui conta la sessione
    let bp = own_dev("bbb", now - 60, now, State::Pause, 300.0, Some((90.0, 90)));
    let (out4, _) = combine(&[(a.clone(), true), (bp, true)], &c);
    assert!((out4.pts[0] - 310.0).abs() < 1e-6);
    assert_eq!(out4.state, State::Studying);
    // versione precedente (niente parte di sessione): almeno non va avanti
    let old = own_dev("bbb", now - 60, now - 10, State::Studying, 300.0, None);
    let (out5, _) = combine(&[(a.clone(), true), (old, true)], &c);
    assert!((out5.pts[0] - 400.0).abs() < 1e-6);
}

#[test]
fn combine_still_sums_own_devices_that_studied_at_different_times() {
    let now = rome(2026, 11, 12, 12, 0);
    let c = Clock::new(now, &Rome);
    let a = own_dev("aaa", now - 100, now - 2, State::Studying, 100.0, Some((100.0, 100)));
    let b = own_dev("bbb", 0, now - 30, State::Idle, 500.0, None);
    let (out, _) = combine(&[(a.clone(), true), (b.clone(), true)], &c);
    assert!((out.pts[0] - 602.0).abs() < 1e-6, "{}", out.pts[0]);
    // A fuori dai radar oltre la tolleranza: non è più «in sessione», la sessione di B conta
    let b3 = own_dev("bbb", now - 60, now, State::Studying, 300.0, Some((60.0, 60)));
    let gone = frozen(&a, now - TRACK_GRACE_SECS - 10, &c);
    let (out2, _) = combine(&[gone, (b3.clone(), true)], &c);
    assert!((out2.pts[0] - (100.0 + 300.0)).abs() < 2.0, "{}", out2.pts[0]);
    // A sentito da poco (dentro la tolleranza): resta lei la sessione
    let near = frozen(&a, now - 60, &c);
    let (out3, _) = combine(&[near, (b3, true)], &c);
    assert!(out3.pts[0] < 100.0 + 300.0 - 50.0, "{}", out3.pts[0]);
}

// ---------- ore per esame ----------

fn exam_sum(log: &StudyLog, day: &str) -> u64 {
    log.by_exam.get(day).map(|m| m.values().sum()).unwrap_or(0)
}

#[test]
fn hours_per_exam_follow_the_day_through_every_undo() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 23, 0);
    let (d1, d2) = (key(nd(2026, 11, 12)), key(nd(2026, 11, 13)));
    let mut log = StudyLog::default();
    log.sess_begin(t0);
    log.add_exam_seg(t0, t0 + 1800, "Quiz", "x", 1.5, 0.0, &tz);
    // stesso esame e attività: un tratto solo; altro esame: un altro tratto, anche se il resto è uguale
    log.add_exam_seg(t0 + 1800, t0 + 3000, "Quiz", "x", 1.5, 0.0, &tz);
    log.add_exam_seg(t0 + 3000, t0 + 5400, "Quiz", "y", 1.5, 0.0, &tz);
    assert_eq!(log.sess.as_ref().unwrap().segs.len(), 2);
    assert_eq!((exam_sum(&log, &d1), exam_sum(&log, &d2)), (3600, 1800));
    assert_eq!(log.days[&d1], 3600);
    assert_eq!((log.by_exam[&d1]["x"], log.by_exam[&d1]["y"], log.by_exam[&d2]["y"]), (3000, 600, 1800));
    // un altro dispositivo aveva già i primi 40 minuti
    let mut cut = log.clone();
    assert_eq!(cut.overlap_undo("A", "B", t0 - 60, t0 + 2400, &tz), 2400);
    assert_eq!(cut.by_exam[&d1]["x"], 600);
    for d in [&d1, &d2] {
        assert_eq!(exam_sum(&cut, d), cut.days[d]);
    }
    // o tutta la sessione
    assert!(log.sess_undo(t0, &tz));
    assert!(log.by_exam.is_empty() && log.days.is_empty());
}

#[test]
fn changing_the_exam_of_a_session_moves_hours_not_points() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 10, 0);
    let d = key(nd(2026, 11, 12));
    let mut log = StudyLog::default();
    log.sess_begin(t0);
    log.add_exam_seg(t0, t0 + 600, "Studio", "x", 2.0, 600.0, &tz);
    log.add_exam_seg(t0 + 600, t0 + 900, "Studio", "", 1.0, 0.0, &tz);
    log.add_exam_seg(t0 + 900, t0 + 1000, "Quiz · Chimica", "x", 1.0, 0.0, &tz);
    let before = log.clone();
    log.sess_exam("y", "Studio", "Diritto", &tz);
    // il quiz fatto nel mezzo resta del suo esame
    assert_eq!(log.by_exam[&d], [("x".to_string(), 100), ("y".to_string(), 900)].into());
    assert_eq!(log.what[&d], [("Diritto".to_string(), 900), ("Quiz · Chimica".to_string(), 100)].into());
    assert_eq!((&log.days, &log.pts), (&before.days, &before.pts));
    // e l'annullo toglie dall'esame giusto
    assert!(log.sess_undo(t0, &tz));
    assert!(log.by_exam.is_empty() && log.what.is_empty());
}

#[test]
fn hours_per_exam_never_exceed_the_day_and_add_up_across_devices() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 10, 0);
    let day = nd(2026, 11, 12);
    let mut a = StudyLog::default();
    a.sess_begin(t0);
    a.add_exam_seg(t0, t0 + 1000, "Studio", "x", 1.0, 0.0, &tz);
    a.add_span(t0 + 1000, t0 + 1500, "Studio", &tz); // senza esame (versione di prima)
    a.sub_span(t0, t0 + 300, 1.0, &tz);
    assert_eq!(exam_sum(&a, &key(day)), 1000, "ci stanno ancora");
    a.sub_span(t0, t0 + 700, 1.0, &tz);
    assert_eq!((exam_sum(&a, &key(day)), a.days[&key(day)]), (500, 500));
    let mut b = StudyLog::default();
    b.add_exam_seg(t0 + 9000, t0 + 9100, "Studio", "x", 1.0, 0.0, &tz);
    b.add_exam_seg(t0 + 9100, t0 + 9130, "Studio", "y", 1.0, 0.0, &tz);
    a.set_other("b", b.own());
    let all = a.combined();
    assert_eq!(all.exam_secs(day, day), [("x".to_string(), 600), ("y".to_string(), 30)].into());
    assert!(all.exam_secs(day + Duration::days(1), day).is_empty());
    // un registro di prima si legge, e senza ore per esame il campo non si scrive
    let old: StudyLog = serde_json::from_str(r#"{"days":{"2026-11-12":60}}"#).unwrap();
    assert!(!serde_json::to_string(&old).unwrap().contains("by_exam"));
}

/// «Hai studiato tutto il tempo?»: restano i primi minuti in pista, coi loro punti.
#[test]
fn trim_last_keeps_the_first_part_of_the_session() {
    let tz = Rome;
    let t0 = rome(2026, 11, 12, 15, 0);
    let day = key(nd(2026, 11, 12));
    let mut b = StudyLog::default();
    b.add_span(t0 - 900, t0 - 300, "Quiz", &tz);
    b.add_points(t0 - 900, t0 - 300, 1.0, &tz);
    b.sess_begin(t0);
    b.add_seg(t0, t0 + 3600, "Libro", 2.0, 0.0, &tz);
    b.add_seg(t0 + 4000, t0 + 11_200, "Libro", 1.0, 0.0, &tz);
    b.sess_end(t0 + 11_200);
    assert_eq!(b.last_secs(t0), Some(10_800));
    assert_eq!((b.last_secs(t0 + 1), b.trim_last(t0 + 1, 0, &tz)), (None, 0), "un'altra sessione");
    // ha studiato un'ora e mezza: resta l'ora a ×2 e mezz'ora a ×1
    assert_eq!(b.trim_last(t0, 5400, &tz), 5400);
    assert_eq!(b.days[&day], 600 + 5400);
    assert!((b.pts[&day] - (600.0 + 7200.0 + 1800.0)).abs() < 1e-6);
    assert_eq!(b.last_secs(t0), Some(5400));
    // di nuovo uguale: niente. Per niente: la sessione sparisce, il resto del giorno no
    assert_eq!(b.trim_last(t0, 5400, &tz), 0);
    assert_eq!(b.trim_last(t0, 0, &tz), 5400);
    assert_eq!((b.days[&day], b.last_secs(t0)), (600, None));
}
