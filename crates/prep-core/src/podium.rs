//! Podio della squadra all'avvio: il Gran Premio del mese appena finito, il podio della
//! settimana appena finita e, gli altri giorni, chi ha vinto ieri. Le classifiche vengono dalla
//! mappa di calore che ogni membro manda ([`crate::group::Hist`]): i numeri «in gara» di un
//! periodo finito si azzerano, quelli giorno per giorno no.

use crate::group::{Status, HIST_DAYS};
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

/// Quale classifica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// ieri (il piccolo avviso in Home)
    Day,
    /// la settimana appena finita (lunedì–domenica)
    Week,
    /// il mese appena finito (il Gran Premio)
    Month,
}

/// Primo e ultimo giorno (compresi) della classifica `k` vista il giorno `today`.
pub fn range(k: Kind, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    match k {
        Kind::Day => {
            let d = today - Duration::days(1);
            (d, d)
        }
        Kind::Week => {
            let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
            (monday - Duration::days(7), monday - Duration::days(1))
        }
        Kind::Month => {
            let last = today.with_day(1).unwrap_or(today) - Duration::days(1);
            (last.with_day(1).unwrap_or(last), last)
        }
    }
}

/// Un posto in classifica: chi, punti e secondi di studio nel periodo.
#[derive(Debug, Clone, PartialEq)]
pub struct Place<'a> {
    pub id: &'a str,
    pub status: &'a Status,
    pub pts: f64,
    pub secs: u64,
}

/// Classifica dei giorni da `from` a `to` (compresi), vista il giorno `today`: punti e secondi
/// sommati giorno per giorno dalla mappa di calore. Chi non l'ha mai mandata resta fuori; i
/// giorni oltre la mappa ([`HIST_DAYS`]) non contano. Ordine: punti, poi tempo, poi nome.
pub fn standings<'a>(
    members: impl Iterator<Item = (&'a str, &'a Status)>,
    today: NaiveDate,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<Place<'a>> {
    let mut v: Vec<Place> = members
        .filter_map(|(id, s)| {
            let h = s.hist.as_ref()?;
            let (secs, pts) = (h.on(today), h.pts_signed(today));
            let (mut a, mut b) = (0u64, 0i64);
            let mut d = from;
            while d <= to {
                let i = (today - d).num_days();
                if (0..HIST_DAYS as i64).contains(&i) {
                    a += secs.get(i as usize).copied().unwrap_or(0) as u64;
                    b += pts.get(i as usize).copied().unwrap_or(0);
                }
                d += Duration::days(1);
            }
            Some(Place { id, status: s, pts: b as f64, secs: a })
        })
        .collect();
    v.sort_by(|a, b| b.pts.total_cmp(&a.pts).then(b.secs.cmp(&a.secs)).then(a.status.name.cmp(&b.status.name)));
    // l'ordine viene dai punti veri; mostrati, sotto zero non si va
    for p in &mut v {
        p.pts = p.pts.max(0.0);
    }
    v
}

/// Solo chi ha studiato nel periodo (punti o tempo).
pub fn in_race<'a>(v: Vec<Place<'a>>) -> Vec<Place<'a>> {
    v.into_iter().filter(|p| p.pts >= 0.5 || p.secs > 0).collect()
}

/// Classifiche già mostrate su questo dispositivo (resta qui: non va nei progressi né agli
/// altri). Ogni campo è il primo giorno del periodo («2026-12-14»).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub week: String,
    #[serde(default)]
    pub month: String,
    /// mese il cui Gran Premio è già partito: se l'app si chiude (o si blocca) prima di
    /// «Continua», la volta dopo si mostra il podio semplice al suo posto
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gp_tried: String,
}

fn key(k: Kind, today: NaiveDate) -> String {
    range(k, today).0.format("%Y-%m-%d").to_string()
}

/// Cosa mostrare all'apertura del giorno `today`, nell'ordine: il Gran Premio dal primo del
/// mese, il podio dal lunedì (uno dopo l'altro se cadono insieme); gli altri giorni il piccolo
/// di ieri. Ogni cosa una volta sola.
pub fn due(seen: &Seen, today: NaiveDate) -> Vec<Kind> {
    let mut out = Vec::new();
    if seen.month != key(Kind::Month, today) {
        out.push(Kind::Month);
    }
    if seen.week != key(Kind::Week, today) {
        out.push(Kind::Week);
    }
    if out.is_empty() && seen.day != key(Kind::Day, today) {
        out.push(Kind::Day);
    }
    out
}

/// Segna come già visto tutto quello che tocca il giorno `today` (anche se non c'era niente da
/// mostrare: chi entra in un gruppo a metà settimana non vede il podio di una settimana passata).
pub fn mark(seen: &mut Seen, today: NaiveDate) {
    seen.day = key(Kind::Day, today);
    seen.week = key(Kind::Week, today);
    seen.month = key(Kind::Month, today);
}

/// Segna visto solo `k`, quando lo si chiude (e il piccolo di ieri, che nei giorni di podio
/// non si mostra).
pub fn mark_one(seen: &mut Seen, k: Kind, today: NaiveDate) {
    seen.day = key(Kind::Day, today);
    match k {
        Kind::Week => seen.week = key(Kind::Week, today),
        Kind::Month => seen.month = key(Kind::Month, today),
        Kind::Day => {}
    }
}

/// I numeri degli altri per il periodo `from`–`to` sono completi: di chi studiava in quel
/// periodo (ultima mappa di calore arrivata dentro il periodo) si è già saputo qualcosa dopo la
/// fine. Chi era fermo da prima del periodo non tiene in attesa; chi non ha mai mandato la
/// mappa resta fuori dalla classifica.
pub fn complete<'a>(others: impl Iterator<Item = &'a Status>, from: NaiveDate, to: NaiveDate) -> bool {
    others
        .filter_map(|s| s.hist.as_ref())
        .all(|h| NaiveDate::parse_from_str(&h.day, "%Y-%m-%d").map_or(true, |d| d < from || d > to))
}

/// Il Gran Premio del mese appena finito è già partito una volta su questo dispositivo.
pub fn gp_tried(seen: &Seen, today: NaiveDate) -> bool {
    seen.gp_tried == key(Kind::Month, today)
}

/// Segna che il Gran Premio sta per partire (prima di mostrarlo).
pub fn mark_gp_tried(seen: &mut Seen, today: NaiveDate) {
    seen.gp_tried = key(Kind::Month, today);
}

/// Nome del mese («novembre»).
pub fn month_name(d: NaiveDate) -> &'static str {
    const M: [&str; 12] = [
        "gennaio",
        "febbraio",
        "marzo",
        "aprile",
        "maggio",
        "giugno",
        "luglio",
        "agosto",
        "settembre",
        "ottobre",
        "novembre",
        "dicembre",
    ];
    M[d.month0() as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::group::Hist;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn ranges_cross_months_and_years() {
        // lunedì 4 gennaio 2027: la settimana prima sta a cavallo dell'anno
        assert_eq!(range(Kind::Week, d(2027, 1, 4)), (d(2026, 12, 28), d(2027, 1, 3)));
        // domenica: la settimana finita è quella prima, non quella in corso
        assert_eq!(range(Kind::Week, d(2027, 1, 10)), (d(2026, 12, 28), d(2027, 1, 3)));
        assert_eq!(range(Kind::Month, d(2027, 1, 1)), (d(2026, 12, 1), d(2026, 12, 31)));
        assert_eq!(range(Kind::Month, d(2027, 3, 15)), (d(2027, 2, 1), d(2027, 2, 28)));
        assert_eq!(range(Kind::Day, d(2027, 3, 1)), (d(2027, 2, 28), d(2027, 2, 28)));
    }

    fn st(name: &str, day: NaiveDate, secs: &[u32], pts: &[u32]) -> Status {
        Status {
            name: name.into(),
            hist: Some(Hist {
                day: day.format("%Y-%m-%d").to_string(),
                secs: secs.to_vec(),
                pts: pts.to_vec(),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn standings_sum_the_days_of_the_period() {
        let today = d(2027, 1, 4);
        // [0] = il giorno della mappa. Giulia l'ha mandata oggi, Marco ieri (si riallinea),
        // Sara mai (fuori), Pietro non ha studiato
        let giulia = st("Giulia", today, &[50, 10, 20, 30], &[500, 100, 200, 300]);
        let marco = st("Marco", d(2027, 1, 3), &[40, 40, 40], &[400, 400, 400]);
        let sara = Status { name: "Sara".into(), ..Default::default() };
        let pietro = st("Pietro", today, &[0; 10], &[0; 10]);
        let all = [("g", &giulia), ("m", &marco), ("s", &sara), ("p", &pietro)];
        let (from, to) = range(Kind::Week, today);
        let v = standings(all.iter().map(|(i, s)| (*i, *s)), today, from, to);
        // la settimana finita è 28 dic–3 gen: oggi (50 di Giulia) non conta
        let got: Vec<(&str, f64, u64)> = v.iter().map(|p| (p.id, p.pts, p.secs)).collect();
        assert_eq!(got, [("m", 1200.0, 120), ("g", 600.0, 60), ("p", 0.0, 0)]);
        assert_eq!(in_race(v).len(), 2);
        // un mese che nessuno ha toccato: nessuno in gara, niente podio
        let (from, to) = (d(2026, 6, 1), d(2026, 6, 30));
        assert!(in_race(standings(all.iter().map(|(i, s)| (*i, *s)), today, from, to)).is_empty());
    }

    #[test]
    fn standings_ties_go_to_time_then_name() {
        let today = d(2027, 1, 5);
        let a = st("Bea", today, &[0, 100], &[0, 300]);
        let b = st("Ada", today, &[0, 100], &[0, 300]);
        let c = st("Cleo", today, &[0, 200], &[0, 300]);
        let all = [("a", &a), ("b", &b), ("c", &c)];
        let (from, to) = range(Kind::Day, today);
        let v = standings(all.iter().map(|(i, s)| (*i, *s)), today, from, to);
        assert_eq!(v.iter().map(|p| p.id).collect::<Vec<_>>(), ["c", "b", "a"]);
    }

    #[test]
    fn due_shows_each_period_once() {
        let mut seen = Seen::default();
        // la prima volta: mese e settimana (uno dopo l'altro), niente piccolo
        let tue = d(2026, 12, 15);
        assert_eq!(due(&seen, tue), [Kind::Month, Kind::Week]);
        mark(&mut seen, tue);
        assert!(due(&seen, tue).is_empty());
        // il giorno dopo: il piccolo di ieri
        let wed = d(2026, 12, 16);
        assert_eq!(due(&seen, wed), [Kind::Day]);
        mark(&mut seen, wed);
        // lunedì: il podio della settimana, non il piccolo
        let mon = d(2026, 12, 21);
        assert_eq!(due(&seen, mon), [Kind::Week]);
        mark(&mut seen, mon);
        // aperta la prima volta venerdì: il podio della settimana arriva lo stesso
        assert_eq!(due(&seen, d(2027, 1, 1)), [Kind::Month, Kind::Week]);
        mark(&mut seen, d(2026, 12, 28));
        // venerdì 1 gennaio: il Gran Premio di dicembre
        let jan1 = d(2027, 1, 1);
        assert_eq!(due(&seen, jan1), [Kind::Month]);
        mark(&mut seen, jan1);
        // lunedì 4: la settimana a cavallo del mese
        assert_eq!(due(&seen, d(2027, 1, 4)), [Kind::Week]);
        // il 1° che cade di lunedì: tutti e due, prima il mese
        let mut s2 = Seen::default();
        mark(&mut s2, d(2027, 2, 28));
        assert_eq!(due(&s2, d(2027, 3, 1)), [Kind::Month, Kind::Week]);
        assert_eq!(month_name(range(Kind::Month, d(2027, 3, 1)).0), "febbraio");
    }

    #[test]
    fn mark_one_marks_only_what_was_closed() {
        let jan4 = d(2027, 1, 4);
        let mut seen = Seen::default();
        mark_one(&mut seen, Kind::Month, jan4);
        // chiuso il mese, la settimana resta da vedere; il piccolo no
        assert_eq!(due(&seen, jan4), [Kind::Week]);
        mark_one(&mut seen, Kind::Week, jan4);
        assert!(due(&seen, jan4).is_empty());
        let mut s2 = Seen::default();
        mark(&mut s2, d(2027, 1, 4));
        assert_eq!(due(&s2, d(2027, 1, 5)), [Kind::Day]);
        mark_one(&mut s2, Kind::Day, d(2027, 1, 5));
        assert!(due(&s2, d(2027, 1, 5)).is_empty());
    }

    #[test]
    fn complete_waits_only_for_who_studied_in_the_period() {
        let (from, to) = (d(2026, 12, 7), d(2026, 12, 13));
        let after = st("a", d(2026, 12, 14), &[], &[]);
        let during = st("b", d(2026, 12, 13), &[], &[]);
        let before = st("c", d(2026, 11, 20), &[], &[]);
        let none = Status { name: "d".into(), ..Default::default() };
        assert!(complete([&after, &before, &none].into_iter(), from, to));
        // l'ultima mappa di b è di domenica: forse ha studiato ancora, si aspetta
        assert!(!complete([&after, &during].into_iter(), from, to));
        assert!(complete(std::iter::empty(), from, to));
    }

    #[test]
    fn a_race_that_never_reached_continue_is_not_replayed() {
        let dec15 = d(2026, 12, 15);
        let mut seen = Seen::default();
        assert!(!gp_tried(&seen, dec15));
        mark_gp_tried(&mut seen, dec15);
        // ancora da vedere (il podio semplice al suo posto), ma la gara non riparte
        assert_eq!(due(&seen, dec15)[0], Kind::Month);
        assert!(gp_tried(&seen, dec15));
        // il mese dopo si riprova
        assert!(!gp_tried(&seen, d(2027, 1, 2)));
        // le impostazioni vecchie senza il campo si leggono
        let old: Seen = serde_json::from_str(r#"{"day":"","week":"","month":""}"#).unwrap();
        assert!(old.gp_tried.is_empty());
    }
}
