use chrono::{Duration, FixedOffset, NaiveDate, TimeZone};
use prep_core::gate::keypair;
use prep_core::group::{Card, Group, Hist, Status};
use prep_core::podium::standings;
use prep_core::score::{Run, DAILY_CAP_SECS};
use prep_core::studyday::*;

const CODE: &str = "gruppo-di-prova";
/// lunedì 4 gennaio 2027
const WEEK: &str = "2027-01-04";

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}
/// istante UTC: giorni dal lunedì e ore
fn t(day: i64, h: i64) -> i64 {
    (d(WEEK) + Duration::days(day)).and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp() + h * 3600
}
fn r(uid: &str, pts: i64, secs: u64) -> Racer {
    Racer { uid: uid.into(), pts, secs }
}
fn ch(uid: &str, sk: &str, day: &str, place: &str, at: i64) -> Choice {
    let c = Choice {
        week: WEEK.into(),
        day: day.into(),
        place: place.into(),
        tract: "0123456789abcdef".into(),
        uid: uid.into(),
        at,
        ..Default::default()
    };
    c.sign(CODE, sk).unwrap()
}

// —— bonus ——

fn m(focus: u32, b: Boost) -> f64 {
    Run::default().score_day(0, focus, 0, 0, 0.0, b).mult
}

#[test]
fn si_parte_da_uno_e_mezzo_e_tre_e_mezzo() {
    assert_eq!((m(0, Boost::Full), m(1, Boost::Full)), (1.5, 3.5));
    assert_eq!((m(0, Boost::Half), m(1, Boost::Half)), (1.25, 2.75));
    assert_eq!((m(0, Boost::No), m(1, Boost::No)), (1.0, 2.0));
}

#[test]
fn restano_tetto_e_dieci_ore() {
    let mut run = Run::default();
    run.start(0);
    assert_eq!(run.score_day(6 * 3600, 2, 5, 0, 1.0, Boost::Full).mult, 5.0);
    assert_eq!(run.score_day(6 * 3600, 2, 5, DAILY_CAP_SECS, 1.0, Boost::Full).mult, 1.0);
    // senza bonus è identico a prima
    for s in [0, 1500, 9000] {
        assert_eq!(run.score_day(s, 1, 2, 0, 0.5, Boost::No), run.score_plan(s, 1, 2, 0, 0.5));
    }
}

#[test]
fn a_mezzanotte_ogni_parte_col_suo_giorno() {
    let tz = FixedOffset::east_opt(3600).unwrap();
    let a = tz.with_ymd_and_hms(2027, 1, 7, 23, 0, 0).unwrap().timestamp();
    let v = by_day(a, a + 7200, &tz);
    assert_eq!(v, vec![(a, a + 3600, d("2027-01-07")), (a + 3600, a + 7200, d("2027-01-08"))]);
    let b: Vec<Boost> = v.iter().map(|p| Boost::on(p.2, Some(d("2027-01-07")), None, 0)).collect();
    assert_eq!(b, [Boost::Full, Boost::No]);
    assert_eq!(by_day(a, a, &tz), vec![]);
}

// —— chi sceglie ——

#[test]
fn ha_gia_scelto_tocca_al_migliore_dopo() {
    let v = [r("a", 900, 9), r("b", 800, 9), r("c", 700, 9), r("d", 600, 9)];
    let p = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(order(&v, &[])[0], "a");
    assert_eq!(order(&v, &p(&["a"]))[0], "b");
    assert_eq!(order(&v, &p(&["b", "a"]))[0], "c");
    // tre volte fa: può di nuovo
    assert_eq!(order(&v, &p(&["a", "b", "c"]))[0], "a");
    // in due si alternano; da soli niente; chi non ha studiato non conta
    assert_eq!(order(&v[..2], &p(&["a", "b"])), p(&["a"]));
    assert_eq!(order(&v[..2], &p(&["b", "a"])), p(&["b"]));
    assert!(order(&v[..1], &[]).is_empty());
    assert!(order(&[r("a", 5, 5), r("b", 0, 0)], &[]).is_empty());
}

#[test]
fn parita_uguale_su_ogni_telefono() {
    let a = [r("zoe", 500, 9), r("ada", 500, 9), r("bea", 500, 10)];
    let mut b = a.clone();
    b.reverse();
    assert_eq!(order(&a, &[]), order(&b, &[]));
    assert_eq!(order(&a, &[]), ["bea", "ada", "zoe"]);
}

#[test]
fn stesso_programma_in_qualunque_ordine_arrivino() {
    let k: Vec<_> = (0..3).map(|_| keypair().0).collect();
    let race = [r("a", 900, 9), r("b", 800, 9), r("c", 700, 9)];
    let all = [
        ch("a", &k[0], "2027-01-07", "Siena", t(0, 9)),
        ch("a", &k[0], "2027-01-08", "Pisa", t(0, 20)), // ha cambiato idea in tempo
        ch("b", &k[1], "2027-01-09", "Lucca", t(0, 10)),
        ch("c", &k[2], "2027-01-07", "Arezzo", t(0, 11)),
    ];
    let mut perm: Vec<Vec<usize>> = vec![];
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                let e = 6 - (a + b + c).min(6);
                let v = vec![a, b, c, e];
                if (0..4).all(|i| v.contains(&i)) {
                    perm.push(v);
                }
            }
        }
    }
    assert_eq!(perm.len(), 24);
    for p in perm {
        let mut book = Book::default();
        for (u, sk) in ["a", "b", "c"].iter().zip(&k) {
            book.key(u, &prep_core::gate::public_of(sk).unwrap(), false);
        }
        for i in p {
            book.add(CODE, &all[i], t(0, 21));
            book.add(CODE, &all[i], t(0, 21)); // ripetuta: niente
        }
        let x = plan(CODE, WEEK, &book.good(), &order(&race, &[]), &[], t(0, 22)).unwrap();
        assert_eq!((x.place.as_str(), x.day.as_str(), x.by.as_str()), ("Pisa", "2027-01-08", "a"));
    }
}

#[test]
fn scelte_false_scartate() {
    let (sk, _) = keypair();
    let (evil, _) = keypair();
    let ok = ch("a", &sk, "2027-01-07", "Siena", t(0, 9));
    let mut b = Book::default();
    b.key("a", &prep_core::gate::public_of(&sk).unwrap(), false);
    assert!(b.add(CODE, &ok, t(0, 10)));
    // chi la ripete la cambia
    let mut x = ok.clone();
    x.place = "Roma".into();
    assert!(!b.add(CODE, &x, t(0, 10)));
    // altra squadra
    assert!(!ok.valid("altro-gruppo"));
    // qualcuno si spaccia per «a» con la propria chiave, che è di «e»: non vale, neanche se più nuova
    b.key("e", &prep_core::gate::public_of(&evil).unwrap(), false);
    b.key("a", &prep_core::gate::public_of(&evil).unwrap(), false);
    b.add(CODE, &ch("a", &evil, "2027-01-08", "Roma", t(0, 12)), t(0, 13));
    assert_eq!(b.good(), std::slice::from_ref(&ok));
    // fuori dai giorni, troppo tardi, dal futuro
    for (day, at) in
        [("2027-01-04", t(1, 15)), ("2027-01-11", t(0, 9)), ("2027-01-08", t(1, 22)), ("2027-01-08", t(-2, 0))]
    {
        assert!(!ch("a", &sk, day, "Roma", at).valid(CODE), "{day} {at}");
    }
    assert!(!b.add(CODE, &ch("a", &sk, "2027-01-08", "Roma", t(0, 20)), t(0, 12)));
    assert_eq!(b.good(), [ok]);
    // l'amministratore dice che quella chiave è di un altro: la scelta cade
    b.key("z", &prep_core::gate::public_of(&sk).unwrap(), true);
    assert!(b.good().is_empty());
}

#[test]
fn due_dispositivi_con_chiavi_diverse() {
    let (s1, p1) = keypair();
    let (s2, p2) = keypair();
    let (c1, c2) = (ch("a", &s1, "2027-01-07", "Siena", t(0, 9)), ch("a", &s2, "2027-01-08", "Pisa", t(0, 10)));
    // chiavi e scelte in tutti gli ordini: ogni telefono dà la stessa risposta
    let mut seen = vec![];
    for n in 0..24 {
        let mut left = vec![0, 1, 2, 3];
        let mut b = Book::default();
        let mut n = n;
        for k in (1..=4).rev() {
            match left.remove(n % k) {
                0 => b.key("a", &p1, false),
                1 => b.key("a", &p2, false),
                2 => drop(b.add(CODE, &c1, t(0, 11))),
                _ => drop(b.add(CODE, &c2, t(0, 11))),
            }
            n /= k;
        }
        assert_eq!(b.good(), std::slice::from_ref(&c2));
        seen.push(b);
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]));
}

#[test]
fn quanto_pesa_nello_stato() {
    let sk = keypair().0;
    let c = ch("0123456789abcdef0123456789abcdef", &sk, "2027-01-07", "Piazza della Repubblica, San Miniato", t(0, 9));
    let one = serde_json::to_string(&c).unwrap().len();
    let s = Sday {
        v: VERSIONE,
        choices: vec![c; 4],
        off: vec!["2027-01-07".into(); 3],
        trace: (1..=40).map(|i| i * 4500).collect(),
        trace_day: "2027-01-07".into(),
        risposte: vec![Risposta { week: WEEK.into(), at: t(0, 9), no: vec!["2027-01-07".into(); 3] }; 2],
    };
    let all = serde_json::to_string(&s).unwrap().len();
    println!("una scelta {one} byte, campo intero {all}");
    assert!(all < 3000);
}

#[test]
fn chi_non_tocca_non_passa_davanti() {
    let k: Vec<_> = (0..2).map(|_| keypair().0).collect();
    let race = [r("a", 900, 9), r("b", 800, 9), r("c", 700, 9)];
    let b = ch("b", &k[1], "2027-01-08", "Lucca", t(0, 8));
    let a = ch("a", &k[0], "2027-01-07", "Siena", t(0, 20));
    let c = [b.clone(), a.clone()];
    assert_eq!(pick(WEEK, &c, &order(&race, &[])), Some(&a));
    // «a» ha appena scelto: tocca a «b», e la scelta di «a» non vale
    let o = order(&race, &["a".to_string()]);
    assert_eq!(pick(WEEK, &c, &o), Some(&b));
    assert_eq!(pick(WEEK, &c[1..], &o), None);
}

#[test]
fn lunedi_il_primo_martedi_il_secondo() {
    let o = ["a", "b", "c"].map(String::from);
    let at = |d, h| turn(WEEK, &o, t(d, h)).map(String::as_str);
    assert_eq!((at(0, 7), at(0, 21)), (Some("a"), Some("a")));
    assert_eq!((at(0, 22), at(1, 21)), (Some("b"), Some("b")));
    assert_eq!((at(1, 22), at(3, 0)), (None, None));
    let k: Vec<_> = (0..2).map(|_| keypair().0).collect();
    // «a» si sveglia martedì, quando «b» ha già scelto: fra le scelte di martedì vince chi è più su,
    // ma quella fatta lunedì in tempo vince su tutte
    let b1 = ch("b", &k[1], "2027-01-08", "Lucca", t(1, 8));
    assert_eq!(pick(WEEK, std::slice::from_ref(&b1), &o), Some(&b1));
    let b0 = ch("b", &k[1], "2027-01-08", "Lucca", t(0, 8));
    let a1 = ch("a", &k[0], "2027-01-07", "Siena", t(1, 9));
    assert_eq!(pick(WEEK, &[a1, b0.clone()], &o), Some(&b0));
}

#[test]
fn nessuno_sceglie_si_rifa_una_strada_gia_fatta() {
    let o = ["a".to_string(), "b".to_string()];
    let k = keypair().0;
    let mut old = [ch("a", &k, "2027-01-07", "Siena", t(0, 9)), ch("a", &k, "2027-01-07", "Pisa", t(0, 9))];
    old[1].tract = "fedcba9876543210".into();
    let past: Vec<&Choice> = old.iter().collect();
    assert_eq!(plan(CODE, WEEK, &[], &o, &past, t(1, 21)), None);
    let p = plan(CODE, WEEK, &[], &o, &past, t(1, 22)).unwrap();
    assert_eq!((p.day.as_str(), p.by.as_str()), ("2027-01-07", ""));
    // uguale per tutti, in qualunque ordine e anche dopo
    let rev: Vec<&Choice> = old.iter().rev().collect();
    assert_eq!(plan(CODE, WEEK, &[], &o, &rev, t(2, 5)), Some(p));
    // niente da rifare, o da soli: quella settimana si salta
    assert_eq!(plan(CODE, WEEK, &[], &o, &[], t(2, 5)), None);
    assert_eq!(plan(CODE, WEEK, &[], &[], &past, t(2, 5)), None);
}

#[test]
fn giorno_partito_non_cambia_piu() {
    let k = keypair().0;
    let o = ["a".to_string(), "b".to_string()];
    let lucca = ch("b", &k, "2027-01-07", "Lucca", t(0, 9));
    let held = plan(CODE, WEEK, &[], &o, &[&lucca], t(1, 23));
    // la scelta di «a» (telefono spento) arriva mercoledì: vale
    let c = [ch("a", &k, "2027-01-09", "Siena", t(0, 9))];
    let fresh = plan(CODE, WEEK, &c, &o, &[&lucca], t(2, 9));
    assert_eq!(keep(held.clone(), fresh.clone(), d("2027-01-06")).unwrap().place, "Siena");
    // arriva giovedì, a giorno partito: niente secondo study day
    assert_eq!(keep(held.clone(), fresh.clone(), d("2027-01-07")).unwrap().place, "Lucca");
    // la settimana dopo si riparte
    let next = Plan { week: "2027-01-11".into(), day: "2027-01-14".into(), ..fresh.clone().unwrap() };
    assert_eq!(keep(held.clone(), Some(next.clone()), d("2027-01-11")), Some(next));
    // retrodatata, su un giorno già passato e senza niente in mano: non dà niente
    assert_eq!(keep(None, fresh, d("2027-01-10")), None);
}

#[test]
fn il_secondo_gia_fatto_resta() {
    let k: Vec<_> = (0..2).map(|_| keypair().0).collect();
    let o = ["a".to_string(), "b".to_string()];
    // «a» sceglie venerdì ma è senza rete; «b» sceglie mercoledì, e quel giorno si studia davvero
    let c = [ch("a", &k[0], "2027-01-08", "Siena", t(0, 9)), ch("b", &k[1], "2027-01-06", "Lucca", t(1, 9))];
    let held = plan(CODE, WEEK, &c[..1], &o, &[], t(0, 9));
    let traccia = |uid: &str| (uid.to_string(), "2027-01-06".to_string());
    let vissuti = [traccia("c")];
    let settimana = |today: &str, now: i64, vissuti: &[(String, String)]| {
        let fatto = partito(WEEK, &c, &o, vissuti, d(today));
        let fresco = fatto.clone().or_else(|| plan(CODE, WEEK, &c, &o, &[], now));
        keep(cede(held.clone(), fatto.as_ref(), d(today), false), fresco, d(today))
    };
    // il giorno stesso: vale quello del secondo, anche per chi aveva in mano venerdì
    assert_eq!(settimana("2027-01-06", t(2, 12), &vissuti).unwrap().place, "Lucca");
    // il giorno dopo: niente secondo study day venerdì
    assert_eq!(settimana("2027-01-07", t(3, 9), &vissuti), None);
    // scelta fuori turno (il secondo di lunedì) o di un terzo: la traccia non basta a scavalcare
    for (uid, sk, at) in [("b", &k[1], t(0, 9)), ("z", &k[1], t(1, 9))] {
        let c = [c[0].clone(), ch(uid, sk, "2027-01-06", "Lucca", at)];
        assert_eq!(partito(WEEK, &c, &o, &vissuti, d("2027-01-07")), None, "{uid}");
    }
    // l'ha fatto solo chi l'ha scelto: agli altri resta venerdì
    assert_eq!(partito(WEEK, &c, &o, &[traccia("b")], d("2027-01-07")), None);
    // chi apre solo venerdì e non ha ancora studiato si allinea; se ha già cominciato, finisce
    let fatto = partito(WEEK, &c, &o, &vissuti, d("2027-01-08"));
    assert_eq!(cede(held.clone(), fatto.as_ref(), d("2027-01-08"), false), None);
    assert_eq!(cede(held.clone(), fatto.as_ref(), d("2027-01-08"), true), held);
    // nessuno l'ha fatto: vale chi ha vinto
    assert_eq!(settimana("2027-01-07", t(3, 9), &[]).unwrap().place, "Siena");
    // un giorno che deve ancora venire non conta, qualunque cosa dica chi lo manda
    assert_eq!(settimana("2027-01-05", t(1, 12), &vissuti).unwrap().place, "Siena");
}

#[test]
fn le_volte_prima_si_ricalcolano() {
    let k: Vec<_> = (0..2).map(|_| keypair().0).collect();
    let mk = |uid: &str, sk: &str, w: i64| {
        let m = d(WEEK) + Duration::days(7 * w);
        let mut c = ch(uid, sk, "2027-01-07", "Siena", t(7 * w, 9));
        c.week = m.format("%Y-%m-%d").to_string();
        c.day = (m + Duration::days(3)).format("%Y-%m-%d").to_string();
        c.sign(CODE, sk).unwrap()
    };
    let mut b = Book::default();
    for (u, sk) in ["a", "b"].iter().zip(&k) {
        b.key(u, &prep_core::gate::public_of(sk).unwrap(), false);
    }
    // settimane -5..-1; la -3 senza scelta: non è una «volta»
    for (u, w) in [(0, -5), (1, -4), (0, -2), (1, -1)] {
        assert!(b.add(CODE, &mk(["a", "b"][u], &k[u], w), t(0, 0)));
    }
    let good = b.good();
    let v = chosen(&past(WEEK, &good, |_| vec![r("a", 9, 9), r("b", 8, 9), r("c", 7, 9)]));
    assert_eq!(v.iter().rev().take(2).collect::<Vec<_>>(), ["b", "a"]);
    assert_eq!(order(&[r("a", 9, 9), r("b", 8, 9), r("c", 7, 9)], &v)[0], "c");
}

// —— coi tipi veri del gruppo ——

fn st(uid: &str, at: i64, secs: Vec<u32>) -> Status {
    let mult = 2;
    Status {
        uid: uid.into(),
        dev: format!("dev-{uid}"),
        name: uid.into(),
        at,
        day: WEEK.into(),
        hist: Some(Hist { day: WEEK.into(), pts: secs.iter().map(|s| s * mult).collect(), secs, ..Default::default() }),
        ..Default::default()
    }
}

#[test]
fn passa_dalle_schede_anche_attraverso_una_versione_vecchia() {
    let (sk, pk) = keypair();
    let now = t(0, 12);
    let c = ch("a", &sk, "2027-01-07", "Siena", t(0, 9));
    let mut a = st("a", now - 600, vec![0, 3600]);
    a.sday = Some(Box::new(Sday { choices: vec![c.clone()], ..Default::default() }));
    // la versione vecchia legge lo stato saltando il campo, e lo ripete senza
    let mut json = serde_json::to_value(&a).unwrap();
    assert!(json.get("sday").is_some());
    json.as_object_mut().unwrap().remove("sday");
    let mut via_old: Status = serde_json::from_value(json).unwrap();
    via_old.at = now - 60; // più recente
    let card = |s: Status| Card { dev: s.dev.clone(), seen: s.at, status: s };
    for swap in [false, true] {
        let mut g = Group { code: CODE.into(), ..Default::default() };
        let mut v = vec![a.clone(), via_old.clone()];
        if swap {
            v.reverse();
        }
        for s in v {
            g.card_in_from(card(s), now, false);
        }
        let got = g.members["a"].devices["dev-a"].status.sday.clone();
        let mut b = Book::default();
        b.key("a", &pk, false);
        assert!(b.add(CODE, &got.expect("scelta persa").choices[0], now), "swap {swap}");
    }
}

#[test]
fn vincitore_dalla_classifica_vera() {
    let today = d(WEEK);
    let v = [st("a", 1, vec![9999, 100, 100]), st("b", 1, vec![0, 150, 151]), st("c", 1, vec![0; 9])];
    let p =
        standings(v.iter().map(|s| (s.uid.as_str(), s)), today, today - Duration::days(7), today - Duration::days(1));
    // lo studio di lunedì non conta: la settimana è chiusa
    assert_eq!(order(&race(&p), &[]), ["b", "a"]);
}

#[test]
fn piu_dispositivi_della_stessa_persona() {
    let s = |o: &str, tr: &[u32]| Sday {
        off: vec![o.into()],
        trace: tr.to_vec(),
        trace_day: WEEK.into(),
        ..Default::default()
    };
    let m = Sday::merge([s("2027-01-07", &[10]), s("2027-01-08", &[10, 30])].iter()).unwrap();
    assert_eq!((m.off.len(), m.trace.clone()), (2, vec![10, 30]));
    assert!(Sday::merge([].iter()).is_none());
}

// —— meta e recupero ——

#[test]
fn meta_comune() {
    // 3 h (tetto), 2 h, 1 h: 6 h × 70% = 4 h 12, ai 5 minuti
    let g = goal(&[vec![5 * 3600; 14], vec![0, 7200, 7200, 0], vec![3600, 0, 0]]);
    assert_eq!(g, 15_300);
    // chi non ha mai studiato: 25 minuti a testa
    assert_eq!(goal(&[vec![], vec![0; 14]]), 3000);
}

#[test]
fn recupero_solo_a_chi_spetta() {
    let (day, d0) = (d("2027-01-07"), t(3, 0));
    let f = |today: &str, off: Option<i64>, secs, used, next: Option<&str>| {
        recover(d(today), day, d0, off, secs, used, next.map(d))
    };
    let ok = Some(d0 - 1);
    assert_eq!(f("2027-01-08", ok, 0, false, None), Recover::Until(d("2027-01-13")));
    assert_eq!(f("2027-01-13", ok, 299, false, Some("2027-01-15")), Recover::Until(d("2027-01-13")));
    assert_eq!(f("2027-01-14", ok, 0, false, Some("2027-01-15")), Recover::TooLate);
    assert_eq!(f("2027-01-07", ok, 0, false, None), Recover::NotYet);
    assert_eq!(f("2027-01-08", Some(d0), 0, false, None), Recover::NotOff); // segnato a giorno iniziato
    assert_eq!(f("2027-01-08", None, 0, false, None), Recover::NotOff);
    assert_eq!(f("2027-01-08", ok, 300, false, None), Recover::WasThere);
    assert_eq!(f("2027-01-08", ok, 0, true, None), Recover::Done);
}

#[test]
fn recupero_due_ore_poi_normale() {
    let (r, s) = (d("2027-01-09"), Some(d("2027-01-07")));
    assert_eq!(Boost::on(r, s, Some(r), RECOVER_MAX - 1), Boost::Half);
    assert_eq!(Boost::on(r, s, Some(r), RECOVER_MAX), Boost::No);
    assert_eq!(Boost::on(d("2027-01-07"), s, None, 9 * 3600), Boost::Full);
}

#[test]
fn fantasmi() {
    let t = [2000, 5000, 9000];
    assert_eq!(ghost(&t, 0), 0.0);
    assert_eq!(ghost(&t, 450), 1000.0);
    assert_eq!(ghost(&t, 900), 2000.0);
    assert_eq!(ghost(&t, 2700), 9000.0);
    assert_eq!(ghost(&t, 99_999), 9000.0);
    assert_eq!(ghost(&[], 5), 0.0);
}

// —— la strada ——

/// 20 km al limite di 50, 100 km a 130, 5 km a 30
fn strada() -> String {
    let p = |da: u32, a: u32, t: &str, lim: u16| format!(r#"{{"da":{da},"a":{a},"t":"{t}","c":1,"lim":{lim}}}"#);
    let pezzi = [p(0, 20_000, "statale", 50), p(20_000, 120_000, "autostrada", 130), p(120_000, 125_000, "urbana", 30)];
    format!(r#"{{"v":1,"da":"Uno","a":"Due","m":125000,"x":[0,9],"y":[0,9],"pezzi":[{}]}}"#, pezzi.join(","))
}

#[test]
fn andata_e_ritorno() {
    let tr = Tract::open(strada().as_bytes()).unwrap();
    let r = Road::new(&tr.pezzi);
    let l = r.secs();
    assert!((l - (20.0 / 50.0 + 100.0 / 130.0 + 5.0 / 30.0) * 3600.0).abs() < 1e-6);
    let near = r.spot(l - 0.01);
    assert!(!near.back && (near.s - 125_000.0).abs() < 1.0);
    let back = r.spot(l + 60.0);
    assert!(back.back && back.trips == 1 && back.s < 125_000.0);
    assert!((r.spot(l * 2.0 + 60.0).s - r.spot(60.0).s).abs() < 1e-3);
    assert_eq!(r.spot(l * 6.5).trips, 6);
    // la macchina va davvero al limite × 1 punto al secondo, senza salti
    let mut old = r.spot(0.0);
    for i in 1..(l * 2.5) as i64 {
        let s = r.spot(i as f64);
        assert!((s.s - old.s).abs() <= 131.0 / 3.6, "{i}");
        old = s;
    }
    for x in [f64::NAN, f64::INFINITY, -5.0] {
        assert_eq!(r.spot(x).s, 0.0);
    }
}

#[test]
fn tratti_guasti_rifiutati() {
    let ok = strada();
    for (a, b) in [
        ("\"v\":1", "\"v\":0"),
        ("125000", "125001"),
        ("\"a\":20000", "\"a\":19000"),
        ("\"lim\":130", "\"lim\":900"),
        ("\"lim\":130", "\"lim\":0"),
    ] {
        assert!(Tract::open(ok.replacen(a, b, 1).as_bytes()).is_none(), "{b}");
    }
    assert!(Tract::open(ok.replace("Due", &"x".repeat(80)).as_bytes()).is_none());
    assert!(Tract::open(b"{").is_none());
}

#[test]
fn il_file_viaggia_a_pezzi() {
    // roba che non si comprime: più parti
    let mut x = 7u32;
    let rumore: String = (0..150_000)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            char::from(33 + (x >> 25) as u8 % 90)
        })
        .filter(|c| *c != '"' && *c != '\\')
        .collect();
    let json = strada().replace("\"v\":1", &format!("\"v\":1,\"z\":\"{rumore}\""));
    let all = pack(json.as_bytes()).unwrap();
    assert!(all.len() > 4 && all.iter().all(|p| p.len() <= PART));
    let want = parts(&all[0]).unwrap();
    assert_eq!(want, all[1..].iter().map(|p| tract_hash(p)).collect::<Vec<_>>());
    assert_eq!(unpack(&all[1..]).unwrap(), json.as_bytes());
    // stesso file, stessa impronta: due telefoni non lo spezzano in modo diverso
    assert_eq!(pack(json.as_bytes()).unwrap()[0], all[0]);
    // indici rotti e parti mescolate
    assert!(parts(b"PSDAY1 ").is_none() && parts(b"PSDAY1 012").is_none() && parts(b"\xff\xd8jpg").is_none());
    assert!(parts(format!("PSDAY1 {}", "0123456789abcdef".repeat(9999)).as_bytes()).is_none());
    let mut mixed = all[1..].to_vec();
    mixed.swap(0, 1);
    assert_ne!(unpack(&mixed).as_deref(), Some(json.as_bytes()));
}

// —— quando ci sei? ——

fn risp(at: i64, no: &[&str]) -> Risposta {
    Risposta { week: WEEK.into(), at, no: no.iter().map(|d| d.to_string()).collect() }
}

#[test]
fn quale_settimana_si_chiede() {
    let q = |s: &str, scelto| settimana_chiesta(d(s), scelto);
    // da venerdì a domenica la prossima, anche se quella di questa è scelta (e a cavallo dell'anno)
    for g in ["2027-01-01", "2027-01-02", "2027-01-03"] {
        assert_eq!(q(g, true), Some(d("2027-01-04")), "{g}");
    }
    assert_eq!(q("2026-12-25", false), Some(d("2026-12-28")));
    // lunedì e martedì questa, finché non è scelta
    assert_eq!((q("2027-01-04", false), q("2027-01-05", false)), (Some(d(WEEK)), Some(d(WEEK))));
    assert_eq!((q("2027-01-04", true), q("2027-01-05", true)), (None, None));
    assert_eq!((q("2027-01-06", false), q("2027-01-07", false)), (None, None));
    assert_eq!(giorni(d("2026-12-28"))[3..6], [d("2026-12-31"), d("2027-01-01"), d("2027-01-02")]);
}

#[test]
fn risposte_cattive_ripulite() {
    let ok = risp(t(0, 9), &["2027-01-09", "2027-01-09", "2027-01-07", "2027-01-04", "2027-01-14", "x"]);
    let mut s = Sday {
        risposte: vec![
            Risposta { week: "2027-01-05".into(), ..ok.clone() }, // non è un lunedì
            Risposta { week: "ieri".into(), ..ok.clone() },
            risp(t(30, 0), &[]), // nel futuro
            risp(-1, &[]),
            ok.clone(),
            risp(t(0, 8), &[]), // doppione più vecchio
        ],
        ..Default::default()
    };
    s.sanitize();
    assert_eq!(s.risposte, [risp(t(0, 9), &["2027-01-04", "2027-01-07", "2027-01-09"])]);
    // al più due settimane, le ultime
    let w = |i: i64| {
        let week = (d(WEEK) + Duration::days(7 * i)).to_string();
        Risposta { week, at: t(0, 0) + 7 * 86400 * i, no: vec![] }
    };
    s.risposte = (0..4).map(w).collect();
    s.sanitize();
    assert_eq!(s.risposte, [w(2), w(3)]);
    // una data nel futuro non vale, finché non arriva
    let f = Sday { off: vec!["2027-01-07".into()], risposte: vec![risp(t(1, 0), &[])], ..Default::default() };
    assert!(f.risposta(d(WEEK), t(0, 0)).is_none() && f.non_puo(d("2027-01-07"), t(0, 0)));
    assert!(!f.non_puo(d("2027-01-07"), t(1, 1)));
}

#[test]
fn fra_dispositivi_vale_l_ultima_risposta() {
    let now = t(1, 0);
    let auto = Sday { off: vec!["2027-01-07".into(), "2026-12-30".into()], ..Default::default() };
    let a =
        Sday { off: vec!["2027-01-08".into()], risposte: vec![risp(t(0, 9), &["2027-01-08"])], ..Default::default() };
    let b = Sday { risposte: vec![risp(t(0, 10), &["2027-01-09"])], ..Default::default() };
    for v in [[&auto, &a, &b], [&b, &a, &auto]] {
        let m = Sday::merge(v.into_iter()).unwrap();
        assert_eq!(m.risposte, b.risposte);
        // il sì di dopo batte il no automatico, anche per le versioni vecchie che leggono `off`
        assert_eq!(m.off, ["2026-12-30", "2027-01-09"]);
        assert!(!m.non_puo(d("2027-01-07"), now) && !m.non_puo(d("2027-01-08"), now));
        assert!(m.non_puo(d("2027-01-09"), now));
    }
}

#[test]
fn si_adotta_senza_perdere_l_ora_del_no() {
    let mut mie = vec![];
    // qui c'erano due no automatici (riposo)
    let mut off: std::collections::BTreeMap<String, (bool, i64)> =
        [("2027-01-07".to_string(), (true, 100)), ("2027-01-08".to_string(), (true, 100))].into();
    let r = risp(t(0, 9), &["2027-01-08"]);
    adotta(&mut mie, std::slice::from_ref(&r), &mut off, t(1, 0), utc);
    assert_eq!(off["2027-01-07"], (false, r.at));
    assert_eq!(off["2027-01-08"], (true, 100), "resta l'ora del primo no");
    assert_eq!(off["2027-01-09"], (false, r.at));
    // una più vecchia, o nel futuro, non cambia niente
    let prima = (mie.clone(), off.clone());
    adotta(&mut mie, &[risp(t(0, 8), &[]), risp(t(3, 0), &[])], &mut off, t(1, 0), utc);
    assert_eq!((mie, off), prima);
    // dei giorni già passati quando si risponde resta quello che c'era (serve al recupero)
    let mut off: std::collections::BTreeMap<String, (bool, i64)> = [("2027-01-04".to_string(), (true, 100))].into();
    adotta(&mut vec![], &[risp(t(1, 9), &[])], &mut off, t(1, 9), utc);
    assert_eq!((off["2027-01-04"], off["2027-01-05"]), ((true, 100), (false, t(1, 9))));
}

#[test]
fn chi_c_e_coi_nomi() {
    let now = t(1, 0);
    let p = |nome: &str, attivo, off: bool, r: Option<&[&str]>| Persona {
        nome: nome.into(),
        attivo,
        sday: Sday {
            off: off.then(|| "2027-01-07".to_string()).into_iter().collect(),
            risposte: r.map(|no| risp(t(0, 9), no)).into_iter().collect(),
            ..Default::default()
        },
    };
    let v = [
        p("Anna", false, true, Some(&[])),
        p("Bea", true, false, Some(&["2027-01-07"])),
        p("Carlo", true, true, None),
        p("Dino", false, false, None),
        p(TU, true, false, Some(&[])),
    ];
    let q = Presenze::di(&v, d("2027-01-07"), now);
    assert_eq!((q.possono, q.totale()), (2, 4));
    assert_eq!(q.righe(), "Ci sono: Anna, tu\nNon può: Bea\nNon ha ancora risposto: Carlo");
    assert_eq!(q.breve(), "C’è Anna · non può Bea");
    let q = Presenze::di(&v, d("2027-01-08"), now);
    assert_eq!(q.breve(), "Ci sono Anna e Bea");
    assert_eq!(Presenze::di(&v[2..], d("2027-01-08"), now).breve(), "Nessuna risposta ancora");
}

#[test]
fn la_propria_risposta_in_breve() {
    let w = d(WEEK);
    let no = |v: &[i64]| v.iter().map(|i| (w + Duration::days(*i)).to_string()).collect::<Vec<_>>();
    let c = |v: &[i64], dal: i64| ci_sei(w, &no(v), w + Duration::days(dal));
    assert_eq!(c(&[], 0), "Ci sei tutti i giorni");
    assert_eq!(c(&[4], 0), "Ci sei tranne venerdì");
    assert_eq!(c(&[1, 2, 4, 6], 0), "Ci sei lun, gio e sab");
    assert_eq!(c(&[0, 1, 2, 4, 5, 6], 0), "Ci sei giovedì");
    assert_eq!(c(&[0, 1, 2, 3, 4, 5, 6], 0), "Questa volta non ci sei");
    // i giorni passati non contano
    assert_eq!(c(&[0], 1), "Ci sei tutti i giorni");
}

#[test]
fn giorno_proposto_a_chi_sceglie() {
    assert_eq!(migliore([3, 3, 3, 3, 3, 3, 3], (0, 6)), 3, "a pari, giovedì");
    assert_eq!(migliore([3, 4, 3, 3, 4, 4, 3], (0, 6)), 4);
    assert_eq!(migliore([5, 4, 3, 3, 3, 3, 3], (1, 6)), 1, "il lunedì è passato");
    assert_eq!(migliore([9, 9, 9, 9, 1, 1, 1], (4, 6)), 4);
    assert_eq!(migliore([3, 3, 3, 1, 1, 1, 1], (0, 6)), 0, "nessuno da giovedì: il primo");
}

#[test]
fn si_sceglie_un_giorno_qualsiasi_non_passato() {
    let sk = keypair().0;
    let v = |day: &str, at: i64| ch("a", &sk, day, "Siena", at).valid(CODE);
    // lunedì si può scegliere oggi, o domenica; di martedì il lunedì è passato
    assert!(v("2027-01-04", t(0, 9)) && v("2027-01-10", t(0, 9)) && v("2027-01-05", t(1, 9)));
    assert!(!v("2027-01-04", t(1, 15)));
    assert!(!v("2027-01-11", t(0, 9)) && !v("2027-01-03", t(0, 9)));
}

/// Scelto il lunedì per il lunedì, arrivato a un telefono rimasto spento: non si rifà.
#[test]
fn scelta_di_un_giorno_passato() {
    let sk = keypair().0;
    let c = [ch("a", &sk, "2027-01-04", "Siena", t(0, 9))];
    let order = ["a".to_string(), "b".to_string()];
    let fresco = plan(CODE, WEEK, &c, &order, &[], t(1, 9));
    // la settimana risulta scelta, ma il programma non cade nel passato
    assert!(fresco.as_ref().is_some_and(|p| p.week == WEEK));
    assert_eq!(keep(None, fresco, d("2027-01-05")), None);
}

// —— chi recupera, di domenica e di lunedì ——

#[test]
fn recupero_di_uno_study_day_di_domenica() {
    let sun = d("2027-01-10");
    let day0 = t(6, 0);
    let go = |today| recover(d(today), sun, day0, Some(day0 - 1), 0, false, None);
    assert_eq!(go("2027-01-11"), Recover::Until(d("2027-01-16")));
    assert_eq!(go("2027-01-10"), Recover::NotYet);
}

#[test]
fn convive_con_le_versioni_senza_risposte() {
    // vecchio → nuovo
    let v: Sday = serde_json::from_str(r#"{"off":["2027-01-07"]}"#).unwrap();
    assert!(v.risposte.is_empty() && v.non_puo(d("2027-01-07"), t(0, 0)));
    // senza risposte il campo non c'è
    assert_eq!(serde_json::to_string(&v).unwrap(), r#"{"off":["2027-01-07"]}"#);
    // nuovo → vecchio: il campo in più si salta, restano i giorni
    #[derive(serde::Deserialize)]
    struct Vecchio {
        off: Vec<String>,
    }
    let n = Sday { off: v.off.clone(), risposte: vec![risp(t(0, 9), &["2027-01-07"])], ..Default::default() };
    let json = serde_json::to_string(&n).unwrap();
    assert!(json.contains(r#""risposte":[{"week":"2027-01-04","at":"#));
    assert_eq!(serde_json::from_str::<Vecchio>(&json).unwrap().off, ["2027-01-07"]);
}

// —— gruppi con versioni miste ——

#[test]
fn con_un_app_di_prima_nel_gruppo_si_sceglie_da_giovedi_a_sabato() {
    // le regole di prima: da giovedì a sabato
    let prima = |c: &Choice| c.valid(CODE) && (3..=5).contains(&(d(&c.day) - d(&c.week)).num_days());
    let sk = keypair().0;
    let order = ["a".to_string(), "b".to_string()];
    let vecchie = [ch("z", &sk, "2026-12-31", "Lucca", t(-7, 9))];
    let past: Vec<&Choice> = vecchie.iter().collect();
    // la stessa scelta di lunedì: per la nuova vale, per quella di prima no, e lei rifà il giovedì
    let lun = ch("a", &sk, "2027-01-04", "Siena", t(0, 9));
    assert!(lun.valid(CODE) && !prima(&lun));
    let martedi_sera = t(1, 23);
    let nuovo = plan(CODE, WEEK, std::slice::from_ref(&lun), &order, &past, martedi_sera).unwrap();
    let vecchio = plan(CODE, WEEK, &[], &order, &past, martedi_sera).unwrap();
    assert_eq!((nuovo.day.as_str(), vecchio.day.as_str()), ("2027-01-04", "2027-01-07"), "due study day");
    // perciò: chi non dice la versione (o non ha mai mandato `sday`) è di prima
    let n = Sday { v: VERSIONE, ..Default::default() };
    let v: Sday = serde_json::from_str(r#"{"off":["2027-01-07"]}"#).unwrap();
    assert!(tutti_nuovi([Some(&n), Some(&n)]));
    assert!(!tutti_nuovi([Some(&n), Some(&v)]) && !tutti_nuovi([Some(&n), None]));
    assert_eq!((scelta_fra(0, false), scelta_fra(1, false), scelta_fra(1, true)), ((3, 5), (3, 5), (1, 6)));
    // e quello che si può scegliere vale per tutte e due
    let (da, a) = scelta_fra(0, false);
    for g in &giorni(d(WEEK))[da..=a] {
        let c = ch("a", &sk, &g.to_string(), "Siena", t(0, 9));
        assert!(c.valid(CODE) && prima(&c));
    }
    assert_eq!(serde_json::to_string(&n).unwrap(), r#"{"v":1}"#);
}

fn utc(t: i64) -> Option<NaiveDate> {
    chrono::DateTime::from_timestamp(t, 0).map(|t| t.date_naive())
}

#[test]
fn risposta_di_venerdi_notte_non_si_butta() {
    // in Italia il venerdì comincia quando in UTC è ancora giovedì
    let notte = risp(t(-3, -1), &["2027-01-07"]);
    let mut s = Sday { risposte: vec![notte.clone()], ..Default::default() };
    s.sanitize();
    assert_eq!(s.risposte, [notte]);
}

#[test]
fn scelta_saputa_a_giorno_passato() {
    let p =
        Plan { week: WEEK.into(), day: "2027-01-04".into(), place: "x".into(), tract: "0".repeat(16), by: "a".into() };
    assert_eq!(scoperto(&[], Some(&p), d("2027-01-05")), Some(p.clone()));
    assert_eq!(scoperto(&[], Some(&p), d("2027-01-04")), None, "il giorno stesso è il programma");
    assert_eq!(scoperto(&[], None, d("2027-01-05")), None);
    // la scelta della settimana prima, saputa di lunedì: vale finché si può recuperare
    let c = Choice {
        week: WEEK.into(),
        day: "2027-01-09".into(),
        place: "x".into(),
        tract: "0".repeat(16),
        uid: "a".into(),
        ..Default::default()
    };
    assert_eq!(scoperto(&[&c], None, d("2027-01-11")).map(|p| p.day), Some(c.day.clone()));
    assert_eq!(scoperto(&[&c], None, d("2027-01-16")), None);
}

#[test]
fn choice_rejects_traversal_tract() {
    let (sk, _) = keypair();
    let c = Choice {
        week: WEEK.into(),
        day: "2027-01-07".into(),
        place: "Siena".into(),
        tract: "../settings.json".into(),
        uid: "a".into(),
        at: t(0, 9),
        ..Default::default()
    }
    .sign(CODE, &sk)
    .unwrap();
    assert_eq!(c.tract.len(), 16);
    assert!(!c.valid(CODE));
}

#[test]
fn book_add_prunes_old_weeks_before_max_book() {
    let mut book = Book::default();
    let base = d(WEEK);
    let mut last_at = 0;
    for w in 0..4i64 {
        let week_d = base + Duration::days(w * 7);
        let at = week_d.and_hms_opt(9, 0, 0).unwrap().and_utc().timestamp();
        last_at = at;
        for i in 0..16 {
            let (sk, _) = keypair();
            let c = Choice {
                week: week_d.format("%Y-%m-%d").to_string(),
                day: (week_d + Duration::days(3)).format("%Y-%m-%d").to_string(),
                place: format!("P{i}"),
                tract: "0123456789abcdef".into(),
                uid: format!("u{i}"),
                at,
                ..Default::default()
            }
            .sign(CODE, &sk)
            .unwrap();
            assert!(book.add(CODE, &c, at + 60));
        }
    }
    assert_eq!(book.choices.len(), 64);
    let week5 = base + Duration::days(28);
    let at5 = week5.and_hms_opt(9, 0, 0).unwrap().and_utc().timestamp();
    let (sk5, _) = keypair();
    let c5 = Choice {
        week: week5.format("%Y-%m-%d").to_string(),
        day: (week5 + Duration::days(3)).format("%Y-%m-%d").to_string(),
        place: "Nuova".into(),
        tract: "abcdef0123456789".into(),
        uid: "u5".into(),
        at: at5.max(last_at + 1),
        ..Default::default()
    }
    .sign(CODE, &sk5)
    .unwrap();
    assert!(book.add(CODE, &c5, at5 + 60), "la settimana 5 deve entrare dopo pruning");
    assert!(book.choices.iter().any(|x| x.week == c5.week && x.uid == "u5"));
}
