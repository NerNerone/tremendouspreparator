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
        [("2027-01-05", t(0, 9)), ("2027-01-10", t(0, 9)), ("2027-01-08", t(1, 22)), ("2027-01-08", t(-2, 0))]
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
        choices: vec![c; 4],
        off: vec!["2027-01-07".into(); 3],
        trace: (1..=40).map(|i| i * 4500).collect(),
        trace_day: "2027-01-07".into(),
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
