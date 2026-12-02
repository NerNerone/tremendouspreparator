//! Casi limite del punteggio (score.rs) e dei punti di gruppo (group.rs).
use super::*;
use crate::group::{break_penalty, combine, frozen, live_pts, Clock, FocusBlock, State, Status, DEBUFF_MULT};
use chrono::Utc;

const MIN: i64 = 60;

fn run_at(streak: i64) -> Run {
    Run { acc: streak, since: None, ..Default::default() }
}

/// Orologio UTC a `now`.
fn clock(now: i64) -> Clock {
    Clock::new(now, &Utc)
}

fn studying(c: &Clock, at: i64, mult: f32) -> Status {
    Status {
        state: State::Studying,
        day: c.today.format("%Y-%m-%d").to_string(),
        at,
        mult,
        pts: [100.0, 1000.0, 5000.0, 9000.0],
        today: 100,
        week: 1000,
        month: 5000,
        total: 9000,
        ..Default::default()
    }
}

// ---------- ritmo ----------

#[test]
fn ritmo_confine_degli_scalini() {
    assert_eq!(run_at(STEP_SECS - 1).ritmo(0), 1.0);
    assert_eq!(run_at(STEP_SECS).ritmo(0), 1.25);
    assert_eq!(run_at(2 * STEP_SECS - 1).ritmo(0), 1.25);
    // ultimo scalino prima del tetto e tetto esatto
    assert_eq!(run_at(8 * STEP_SECS - 1).ritmo(0), 2.75);
    assert_eq!(run_at(8 * STEP_SECS).ritmo(0), RITMO_MAX);
    assert_eq!(run_at(i64::MAX / 2).ritmo(0), RITMO_MAX);
}

#[test]
fn ritmo_con_orologio_indietro_o_prima_dell_inizio() {
    let mut r = Run::default();
    r.start(1000);
    // now < since: nessun tempo negativo
    assert_eq!(r.streak(500), 0);
    assert_eq!(r.ritmo(500), 1.0);
    let s = r.score(500, 0, 0, 0);
    assert_eq!(s.mult, 1.0);
    assert_eq!(s.level, 0.0);
    // pausa con orologio indietro: l'accumulato non diventa negativo
    r.pause(500);
    assert_eq!(r.acc, 0);
}

#[test]
fn level_sempre_tra_0_e_1() {
    for st in [0, 1, STEP_SECS, 8 * STEP_SECS, 100 * STEP_SECS, i64::MAX / 4] {
        let l = run_at(st).score(0, 0, 0, 0).level;
        assert!((0.0..=1.0).contains(&l), "level {l} per {st}");
    }
}

#[test]
fn ritmo_attraversa_la_mezzanotte_senza_ripartire() {
    // Run non conosce i giorni: studiare a cavallo della mezzanotte non azzera il ritmo
    let mid = 1_700_000_000 - 1_700_000_000 % 86_400 + 86_400;
    let mut r = Run::default();
    r.start(mid - 30 * MIN);
    assert_eq!(r.ritmo(mid - 1), 1.25);
    assert_eq!(r.ritmo(mid + 30 * MIN), 1.5);
}

// ---------- pit stop ----------

fn run_con_pit(acc: i64, pit_len: i64) -> Run {
    let mut r = Run::default();
    r.start(0);
    r.pause(acc);
    r.resume(acc, acc + pit_len);
    r
}

#[test]
fn pit_di_zero_secondi_dopo_25_minuti_da_le_gomme() {
    let r = run_con_pit(STEP_SECS, 0);
    assert_eq!(r.tyres_until, STEP_SECS + STEP_SECS);
    assert_eq!(r.acc, STEP_SECS);
    assert!(r.score(STEP_SECS, 0, 0, 0).fx & FX_TYRES != 0);
}

#[test]
fn pit_perfetto_richiede_25_minuti_di_studio() {
    assert_eq!(run_con_pit(STEP_SECS - 1, MIN).tyres_until, 0);
    assert!(run_con_pit(STEP_SECS, MIN).tyres_until > 0);
}

#[test]
fn pit_esattamente_10_minuti_e_ancora_perfetto() {
    let r = run_con_pit(STEP_SECS, PERFECT_PIT);
    assert_eq!(r.acc, STEP_SECS, "10' esatti non dimezzano");
    assert!(r.tyres_until > 0);
    // un secondo in più: si dimezza e niente gomme
    let r = run_con_pit(STEP_SECS, PERFECT_PIT + 1);
    assert_eq!(r.acc, STEP_SECS / 2);
    assert_eq!(r.tyres_until, 0);
}

#[test]
fn pit_esattamente_30_minuti_dimezza_senza_azzerare() {
    let r = run_con_pit(4 * STEP_SECS, LONG_PIT);
    assert_eq!(r.acc, 2 * STEP_SECS);
    let r = run_con_pit(4 * STEP_SECS, LONG_PIT + 1);
    assert_eq!(r.acc, 0);
    assert_eq!(r.ritmo(r.since.unwrap()), 1.0);
}

#[test]
fn sosta_lunga_toglie_le_gomme_ancora_attive() {
    let mut r = run_con_pit(STEP_SECS, MIN); // gomme attive
    let t = r.since.unwrap();
    r.pause(t + 5 * MIN);
    r.resume(t + 5 * MIN, t + 5 * MIN + LONG_PIT + 1);
    assert_eq!(r.tyres_until, 0);
}

#[test]
fn gomme_scadono_esattamente_a_tyres_until() {
    let r = run_con_pit(STEP_SECS, MIN);
    let end = r.tyres_until;
    assert!(r.score(end - 1, 0, 0, 0).fx & FX_TYRES != 0);
    assert_eq!(r.score(end, 0, 0, 0).fx & FX_TYRES, 0);
}

#[test]
fn dimezzamento_con_acc_dispari_arrotonda_per_difetto() {
    let r = run_con_pit(STEP_SECS * 2 + 1, 20 * MIN);
    assert_eq!(r.acc, STEP_SECS);
    assert_eq!(r.acc % 1, 0);
}

#[test]
fn pause_ripetuta_e_idempotente() {
    let mut r = Run::default();
    r.start(0);
    r.pause(100);
    r.pause(5000); // già in pausa: non deve aggiungere tempo
    assert_eq!(r.acc, 100);
    assert_eq!(r.streak(99_999), 100);
}

#[test]
fn pit_con_orologio_indietro_non_manda_in_negativo() {
    let mut r = Run::default();
    r.start(0);
    r.pause(2000);
    r.resume(2000, 1000); // now < pit_start
    assert!(r.acc >= 0);
    assert_eq!(r.since, Some(1000));
    assert!(r.ritmo(1000) >= 1.0);
}

#[test]
fn fumo_esattamente_due_pit_no_tre_si() {
    let mut r = Run::default();
    r.start(0);
    let mut t = 0;
    for i in 0..3 {
        t += 2 * MIN;
        r.pause(t);
        r.resume(t, t + MIN);
        t += MIN;
        assert_eq!(r.smoke_until > 0, i == 2, "dopo il pit {i}");
    }
    assert_eq!(r.smoke_until, t + SMOKE_SECS);
    assert!(r.score(t, 0, 0, 0).fx & FX_SMOKE != 0);
    // scade esattamente
    assert_eq!(r.score(r.smoke_until, 0, 0, 0).fx & FX_SMOKE, 0);
}

#[test]
fn fumo_pit_vecchio_esattamente_30_minuti_conta_ancora() {
    let mut r = Run::default();
    r.start(0);
    // due pit a 0 e 10 min, il terzo si chiude a 30' dal primo
    r.pause(0);
    r.resume(0, 0);
    r.pause(MIN);
    r.resume(MIN, MIN);
    r.pause(PITS_WINDOW);
    r.resume(PITS_WINDOW, PITS_WINDOW); // il pit a 0 ha ora esattamente 30' (<=)
    assert_eq!(r.pits.len(), 3);
    assert!(r.smoke_until > 0);
    // un secondo dopo il primo esce dalla finestra
    let mut r = Run::default();
    r.start(0);
    for t in [0, MIN, PITS_WINDOW + 1] {
        r.pause(t);
        r.resume(t, t);
    }
    assert_eq!(r.smoke_until, 0);
}

#[test]
fn fumo_moltiplica_per_0_8_e_non_toglie_il_bonus_concentrazione() {
    let mut r = Run::default();
    r.smoke_until = 100;
    let s = r.score(0, 1, 0, 0);
    assert!((s.mult - (1.0 + FOCUS) * SMOKE).abs() < 1e-9);
}

// ---------- concentrazione ----------

#[test]
fn concentrazione_con_0_1_5_dispositivi() {
    let r = Run::default();
    assert_eq!(r.score(0, 0, 0, 0).fx & FX_FOCUS, 0);
    assert!((r.score(0, 1, 0, 0).mult - 2.0).abs() < 1e-9);
    assert!((r.score(0, 2, 0, 0).mult - 2.1).abs() < 1e-9);
    assert!((r.score(0, 5, 0, 0).mult - 2.4).abs() < 1e-9);
    // estremo: nessun panico, tetto rispettato
    assert_eq!(r.score(0, u32::MAX, 0, 0).mult, CAP);
}

#[test]
fn focus_zero_dopo_bandiera_gialla_toglie_solo_il_bonus() {
    let r = run_at(8 * STEP_SECS);
    let s = r.score(0, 0, 0, 0);
    assert_eq!(s.mult, RITMO_MAX);
    assert_eq!(s.fx & (FX_FOCUS | FX_YELLOW), 0, "score non imposta la bandiera gialla da sola");
    assert!(s.fx & FX_RITMO != 0);
}

// ---------- somma dei bonus, tetto ----------

#[test]
fn tutti_i_bonus_insieme_oltre_il_tetto() {
    let mut r = run_at(8 * STEP_SECS);
    r.tyres_until = 10;
    let s = r.score_plan(0, 5, 9, 0, 1.0);
    assert_eq!(s.mult, CAP);
    assert_eq!(s.fx, FX_RITMO | FX_TYRES | FX_FOCUS | FX_DRAFT | FX_PLAN);
}

#[test]
fn senza_tetto_i_fattori_si_compongono_come_da_tabella() {
    let mut r = run_at(4 * STEP_SECS); // ritmo 2.0
    r.tyres_until = 10;
    r.smoke_until = 10;
    // (2 + 1 + 0.25) * 1.2 * 0.8 * 1.2
    let s = r.score_plan(0, 1, 2, 0, 0.5);
    assert!((s.mult - 3.25 * TYRES * SMOKE * 1.2).abs() < 1e-9);
}

#[test]
fn scia_con_limite() {
    let r = Run::default();
    assert_eq!(r.score(0, 0, 0, 0).fx & FX_DRAFT, 0);
    assert!((r.score(0, 0, 3, 0).mult - 1.3).abs() < 1e-9);
    assert_eq!(r.score(0, 0, 4, 0).mult, DRAFT_MAX);
    assert_eq!(r.score(0, 0, usize::MAX, 0).mult, DRAFT_MAX);
}

#[test]
fn piano_proporzionale_e_fuori_intervallo() {
    let r = Run::default();
    assert!((r.score_plan(0, 0, 0, 0, 2.0).mult - 1.5).abs() < 1e-9);
    assert_eq!(r.score_plan(0, 0, 0, 0, -1.0).mult, 1.0);
    assert_eq!(r.score_plan(0, 0, 0, 0, f64::INFINITY).mult, 1.0 + PLAN_MAX);
    assert_eq!(r.score_plan(0, 0, 0, 0, f64::NEG_INFINITY).mult, 1.0);
}

#[test]
#[ignore = "BUG: plan NaN passa clamp e NaN.min(CAP) vale CAP: mult ×5 senza effetti"]
fn piano_nan_non_da_il_tetto() {
    // BUG-ish: f64::clamp lascia passare NaN e NaN.min(CAP) vale CAP
    let s = Run::default().score_plan(0, 0, 0, 0, f64::NAN);
    assert!(s.mult.is_finite() && s.mult <= 1.0 + PLAN_MAX, "mult {}", s.mult);
    assert!(s.plan.is_finite());
}

// ---------- tetto giornaliero ----------

#[test]
fn tetto_giornaliero_esatto() {
    let r = run_at(8 * STEP_SECS);
    assert!(r.score(0, 1, 3, DAILY_CAP_SECS - 1).mult > 1.0);
    let s = r.score_plan(0, 1, 3, DAILY_CAP_SECS, 1.0);
    assert_eq!(s, Score::ONE);
    assert_eq!(r.score(0, 1, 3, u64::MAX), Score::ONE);
}

#[test]
fn tetto_giornaliero_non_fa_tagli_a_meta_secondo() {
    // il tetto si valuta sui secondi già fatti: all'ultimo secondo sotto soglia il moltiplicatore
    // pieno vale ancora per il secondo che porta a 10 h (nessuna quota parziale)
    let r = run_at(8 * STEP_SECS);
    let full = r.score(0, 0, 0, DAILY_CAP_SECS - 1).mult;
    assert_eq!(full, RITMO_MAX);
    assert_eq!(r.score(0, 0, 0, DAILY_CAP_SECS).mult, 1.0);
}

// ---------- costanti ----------

#[test]
fn costanti_coerenti() {
    // ritmo + concentrazione + piano (4,5) con le gomme supera il tetto
    assert!((RITMO_MAX + FOCUS + PLAN_MAX) * TYRES > CAP);
    assert!(DEBUFF_MULT < 1.0 && DEBUFF_MULT > 0.0);
    assert_eq!(LAP_PTS, 60.0);
    // i flag sono bit distinti
    let all = [FX_RITMO, FX_TYRES, FX_FOCUS, FX_SMOKE, FX_DRAFT, FX_YELLOW, FX_PLAN, FX_PB];
    assert_eq!(all.iter().fold(0u8, |a, b| a | b), 255);
    assert_eq!(all.iter().map(|b| b.count_ones()).sum::<u32>(), 8);
}

// ---------- group.rs: punti in tempo reale ----------

const NOW: i64 = 1_700_000_000; // 2023-11-14 (martedì) 22:13:20 UTC

#[test]
fn live_pts_in_pista_moltiplica_i_secondi_dal_ultimo_aggiornamento() {
    let c = clock(NOW);
    let s = studying(&c, NOW - 100, 2.5);
    let p = live_pts(&s, &c);
    assert_eq!(p, [100.0 + 250.0, 1000.0 + 250.0, 5000.0 + 250.0, 9000.0 + 250.0]);
}

#[test]
fn live_pts_idle_non_cresce() {
    let c = clock(NOW);
    let mut s = studying(&c, NOW - 100, 2.5);
    s.state = State::Idle;
    assert_eq!(live_pts(&s, &c), s.pts);
    s.state = State::Pause;
    assert_eq!(live_pts(&s, &c), s.pts);
}

#[test]
fn live_pts_aggiornamento_nel_futuro_o_ora_non_aggiunge() {
    let c = clock(NOW);
    let s = studying(&c, NOW + 500, 3.0);
    assert_eq!(live_pts(&s, &c), s.pts);
    let s = studying(&c, NOW, 3.0);
    assert_eq!(live_pts(&s, &c), s.pts);
}

#[test]
fn live_pts_aggiornamento_vecchio_e_limitato_a_6_ore() {
    let c = clock(NOW);
    let s = studying(&c, NOW - 20 * 3600, 2.0);
    let p = live_pts(&s, &c);
    assert_eq!(p[3], 9000.0 + 6.0 * 3600.0 * 2.0);
}

#[test]
fn live_pts_a_cavallo_della_mezzanotte_oggi_solo_dopo_mezzanotte() {
    let c = clock(NOW);
    // ultimo aggiornamento 1 ora prima di mezzanotte; adesso sono 22:13 → mezzanotte appena passata
    let c = Clock { ..c };
    let at = c.day0 - 3600;
    let now = c.day0 + 600;
    let mut s = studying(&c, at, 2.0);
    // i numeri `today` sono di ieri
    s.day = (c.today - chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
    let c2 = Clock { now, ..c };
    let p = live_pts(&s, &c2);
    assert_eq!(p[0], 600.0 * 2.0, "oggi: solo i 10 minuti dopo mezzanotte (ieri non conta)");
    assert_eq!(p[3], 9000.0 + 4200.0 * 2.0, "totale: tutto il tratto");
}

#[test]
fn live_pts_stesso_giorno_oggi_e_totale_crescono_uguale() {
    let c0 = clock(NOW);
    let c = Clock { now: c0.day0 + 3 * 3600, ..c0 };
    let s = studying(&c, c.day0 + 10, 1.5); // aggiornato 10 s dopo mezzanotte
    let p = live_pts(&s, &c);
    let d = (c.now - (c.day0 + 10)) as f64 * 1.5;
    assert!((p[0] - 100.0 - d).abs() < 1e-6 && (p[3] - 9000.0 - d).abs() < 1e-6);
}

#[test]
fn live_pts_mult_zero_e_versione_senza_punteggio() {
    let c = clock(NOW);
    let mut s = studying(&c, NOW - 10, 0.0);
    s.pts = [0.0; 4];
    // un punto al secondo, partendo dai secondi
    assert_eq!(live_pts(&s, &c), [110.0, 1010.0, 5010.0, 9010.0]);
}

#[test]
fn live_pts_mult_negativo_o_nan_vale_uno() {
    let c = clock(NOW);
    for m in [-3.0f32, f32::NAN] {
        let s = studying(&c, NOW - 10, m);
        assert_eq!(live_pts(&s, &c)[3], 9010.0, "mult {m}");
    }
}

#[test]
#[ignore = "BUG: mult_of non limita il mult di un compagno al tetto CAP"]
fn live_pts_mult_enorme_di_un_compagno_e_limitato_al_tetto() {
    // un compagno (o una versione sbagliata) che manda ×1000 non deve valere più del tetto
    let c = clock(NOW);
    let s = studying(&c, NOW - 100, 1000.0);
    let guadagno = live_pts(&s, &c)[3] - 9000.0;
    assert!(guadagno <= 100.0 * CAP, "guadagno {guadagno}");
}

#[test]
#[ignore = "BUG: mult infinito di un compagno rende infiniti i punti (mult_of senza clamp)"]
fn live_pts_mult_infinito_resta_finito() {
    let c = clock(NOW);
    let s = studying(&c, NOW - 100, f32::INFINITY);
    assert!(live_pts(&s, &c)[3].is_finite());
}

#[test]
fn live_pts_giorno_illeggibile_azzera_oggi_ma_non_il_totale() {
    let c = clock(NOW);
    let mut s = studying(&c, NOW - 10, 2.0);
    s.day = "boh".into();
    let p = live_pts(&s, &c);
    assert_eq!(p[3], 9020.0);
    assert!(p[0] <= 20.0 && p[1] <= 20.0 && p[2] <= 20.0);
}

// ---------- group.rs: combine e frozen ----------

#[test]
fn combine_senza_dispositivi() {
    let (s, on) = combine(&[], &clock(NOW));
    assert!(!on);
    assert_eq!(s, Status::default());
}

#[test]
fn combine_nessuno_studia_mult_uno_e_punti_invariati() {
    let c = clock(NOW);
    let mut a = studying(&c, NOW - 5, 0.0);
    a.state = State::Idle;
    let (o, _) = combine(&[(a.clone(), true)], &c);
    assert_eq!(o.mult, 1.0);
    assert_eq!(o.fx, 0);
    assert_eq!(o.pts, a.pts);
}

#[test]
fn combine_prende_il_mult_piu_alto_tra_i_dispositivi_in_pista() {
    let c = clock(NOW);
    let mut a = studying(&c, NOW, 2.0);
    a.fx = FX_FOCUS;
    let mut b = studying(&c, NOW, 3.5);
    b.fx = FX_RITMO;
    let (o, on) = combine(&[(a, true), (b, true)], &c);
    assert!(on);
    assert_eq!(o.mult, 3.5);
    assert_eq!(o.fx, FX_RITMO);
}

#[test]
fn combine_ignora_il_mult_di_un_dispositivo_non_collegato() {
    let c = clock(NOW);
    let a = studying(&c, NOW, 2.0);
    let b = studying(&c, NOW - 10_000, 4.9);
    let (o, _) = combine(&[(a, true), (b, false)], &c);
    assert_eq!(o.mult, 2.0);
}

#[test]
fn combine_dispositivo_vecchio_senza_punteggio_in_pista_da_mult_uno() {
    let c = clock(NOW);
    let a = studying(&c, NOW, 0.0);
    let (o, _) = combine(&[(a, true)], &c);
    assert_eq!(o.mult, 1.0);
}

#[test]
fn combine_somma_i_punti_dei_dispositivi() {
    let c = clock(NOW);
    let a = studying(&c, NOW - 10, 2.0);
    let b = studying(&c, NOW - 10, 3.0);
    let (o, _) = combine(&[(a.clone(), true), (b.clone(), true)], &c);
    let (pa, pb) = (live_pts(&a, &c), live_pts(&b, &c));
    for i in 0..4 {
        assert!((o.pts[i] - pa[i] - pb[i]).abs() < 1e-9);
    }
}

#[test]
fn combine_chute_e_short_prendono_il_massimo_anche_con_assenti() {
    let c = clock(NOW);
    let mut a = studying(&c, NOW, 1.0);
    a.chute_until = NOW + 100;
    let mut b = studying(&c, NOW, 1.0);
    b.short_until = NOW + 50;
    let (o, _) = combine(&[(a, true), (b, false)], &c);
    assert_eq!((o.chute_until, o.short_until), (NOW + 100, NOW + 50));
}

#[test]
fn frozen_dispositivo_silenzioso_smette_di_accumulare() {
    let c = clock(NOW);
    let s = studying(&c, NOW - 1000, 2.0);
    // visto l'ultima volta 1000 s fa: ben oltre la tolleranza
    let (f, on) = frozen(&s, NOW - 1000, &c);
    assert!(!on);
    assert_eq!(f.state, State::Idle);
    // i punti coincidono con quelli calcolati all'ultimo istante visto
    let fermo = live_pts(&f, &c);
    assert_eq!(fermo, f.pts);
    assert_eq!(fermo[3], 9000.0);
    // visto da poco: continua
    let (f2, on2) = frozen(&s, NOW - 10, &c);
    assert!(on2 && f2.state == State::Studying);
}

#[test]
fn frozen_non_perde_i_punti_dopo_la_mezzanotte() {
    // dispositivo scomparso poco dopo la mezzanotte: oggi vale solo il tratto dopo la mezzanotte
    let c = clock(NOW);
    let at = c.day0 - 1800;
    let mut s = studying(&c, at, 2.0);
    s.day = (c.today - chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
    let last_seen = c.day0 + 300;
    let (f, on) = frozen(&s, last_seen, &c);
    assert!(!on);
    assert_eq!(f.pts[0], 600.0);
    assert_eq!(f.pts[3], 9000.0 + 2100.0 * 2.0);
}

// ---------- group.rs: penalità ----------

#[test]
fn break_penalty_casi_limite() {
    let b = FocusBlock { start: 1000, until: 2000, pts0: 100.0, ..Default::default() };
    // rotto subito: metà dei punti fatti
    assert_eq!(break_penalty(&b, 1000, 300.0), 100.0);
    // a fine blocco o dopo: niente
    assert_eq!(break_penalty(&b, 2000, 300.0), 0.0);
    assert_eq!(break_penalty(&b, 9999, 300.0), 0.0);
    // prima dell'inizio: non più della metà
    assert_eq!(break_penalty(&b, 0, 300.0), 100.0);
    // totale sotto i punti iniziali (calo di punti): niente
    assert_eq!(break_penalty(&b, 1500, 50.0), 0.0);
    // blocco di durata zero o negativa: niente divisioni per zero
    let z = FocusBlock { start: 5, until: 5, pts0: 0.0, ..Default::default() };
    assert!(break_penalty(&z, 5, 10.0).is_finite());
    // NaN non propaga
    assert!(!break_penalty(&b, 1500, f64::NAN).is_nan());
}

#[test]
fn bandiera_gialla_finisce_esattamente_a_until() {
    let b = FocusBlock { start: 0, until: 100, stop: 50, ..Default::default() };
    assert!(b.yellow(99));
    assert!(!b.yellow(100));
    let nostop = FocusBlock { start: 0, until: 100, stop: 0, ..Default::default() };
    assert!(!nostop.yellow(50));
}
