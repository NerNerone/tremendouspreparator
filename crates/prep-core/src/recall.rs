//! Richiami allo studio: al massimo uno al giorno (due in «Agganciami»), all'ora in cui si studia
//! di solito, e solo finché non si comincia. L'app scrive in `reminder.json` la lista già pronta:
//! ogni volta che si studia si rifà, e finita la lista c'è silenzio. Chi la mostra (il receiver
//! Java su Android, il processo `--promemoria` sul computer) non decide niente.

use crate::nudge::{quiet, Level, Nudge, Voice, DAY_UNITS};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Dopo l'ora solita, prima di scrivere.
const AFTER: u32 = 30;
/// Giorni di studio da cui si capisce l'ora solita, e quanti ne servono almeno.
const USUAL_DAYS: usize = 14;
const USUAL_MIN: usize = 4;
/// Finché non si conosce l'ora solita.
const UNKNOWN: (u32, u32) = (14, 0);
/// Android può consegnare fino a un'ora dopo: l'ultimo parte prima.
const LATEST: u32 = 21 * 60 + 30;
const EARLIEST: u32 = 7 * 60 + 30;
const EVENING: (u32, u32) = (20, 30);
/// Giorni, dall'ultimo studio, in cui si scrive a chi non risponde.
const NORMAL: [i64; 5] = [1, 2, 3, 5, 7];
const HOOKED: [i64; 9] = [1, 2, 3, 4, 5, 6, 7, 10, 14];
/// La stessa frase non torna per tanti giorni, se ce n'è un'altra vera.
const AGAIN: i64 = 15;
/// L'iscrizione si ricorda tanti giorni prima.
const ENROLL: i64 = 3;
/// Da quanti giorni prima l'esame entra nelle frasi.
const EXAM_NEAR: i64 = 14;

/// Un avviso pronto. `open` è quello che apre (vedi `notify_action`), `kind` il canale: «richiamo»,
/// «evidenza» (anche col riquadro in alto) o «data» (muto).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub date: String,
    pub hour: u32,
    pub minute: u32,
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub open: String,
    /// quale frase è (per non ripeterla)
    #[serde(default)]
    pub id: String,
}

impl Call {
    pub fn at(&self) -> Option<NaiveDateTime> {
        self.date.parse::<NaiveDate>().ok()?.and_hms_opt(self.hour, self.minute, 0)
    }
}

/// Che cosa c'è di pronto. Solo cose vere anche ad app chiusa da giorni, salvo dove è scritto.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// quiz in pausa: titolo, risposte date, domande
    pub paused: Option<(String, usize, usize)>,
    /// prossimo obiettivo del piano di oggi, ancora aperto (vale solo oggi)
    pub goal: Option<String>,
    /// carte in scadenza entro la fine di ogni giorno, da oggi
    pub due: Vec<usize>,
    /// una carta tra quelle di oggi
    pub card: String,
    /// domande sbagliate da rivedere, e l'argomento della prima
    pub wrong: (usize, String),
    /// serie di giorni, e se oggi conta già
    pub streak: (u32, bool),
    /// esami: nome, giorno, ora, ultimo giorno per iscriversi (vuoti se non si sanno)
    pub exams: Vec<(String, Option<NaiveDate>, String, Option<NaiveDate>)>,
    /// oggi si è già studiato
    pub today: bool,
}

/// L'ora in cui si comincia di solito: quella di mezzo tra i primi inizi degli ultimi giorni.
pub fn usual(starts: &[NaiveDateTime]) -> Option<NaiveTime> {
    let mut first: BTreeMap<NaiveDate, NaiveTime> = BTreeMap::new();
    for s in starts {
        // di notte è ancora la sera prima
        if s.hour() < 4 {
            continue;
        }
        let t = first.entry(s.date()).or_insert(s.time());
        *t = s.time().min(*t);
    }
    let mut v: Vec<NaiveTime> = first.into_values().rev().take(USUAL_DAYS).collect();
    v.sort();
    (v.len() >= USUAL_MIN).then(|| v[v.len() / 2])
}

fn hhmm(m: u32) -> (u32, u32) {
    (m / 60, m % 60)
}

/// L'ora del richiamo: quella scelta, se no mezz'ora dopo la solita.
pub fn hour(n: &Nudge, usual: Option<NaiveTime>) -> (u32, u32) {
    let m = match (crate::reminder::parse_time(&n.at), usual) {
        (Some((h, m)), _) => h * 60 + m,
        (_, Some(t)) => t.hour() * 60 + t.minute() + AFTER,
        _ => UNKNOWN.0 * 60 + UNKNOWN.1,
    };
    hhmm(m.clamp(EARLIEST, LATEST))
}

fn some(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

const WEEK: [&str; 7] = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"];

/// Le ore proposte da «Quando ti ricordo di studiare?».
pub const MEALS: [(&str, &str); 3] = [("Dopo colazione", "08:30"), ("Dopo pranzo", "14:00"), ("Dopo cena", "20:30")];

/// Le frasi vere il giorno `d`, dalla più utile: nome, titolo, testo, che cosa apre.
fn phrases(at: &str, f: &Facts, today: NaiveDate, d: NaiveDate) -> Vec<(&'static str, String, String, &'static str)> {
    let mut v = Vec::new();
    if let Some((t, done, total)) = f.paused.as_ref().filter(|p| p.1 < p.2) {
        let left = some(total - done, "domanda", "domande");
        v.push(("p1", format!("{t}, eri a {done} su {total}"), format!("Ancora {left}."), "pausa"));
        v.push(("p2", format!("Il quiz «{t}» è ancora qui"), format!("Riparte dalla domanda {}.", done + 1), "pausa"));
        v.push(("p3", format!("{left} e «{t}» è finito"), "Riprendi da dove eri.".into(), "pausa"));
    }
    if let Some(g) = f.goal.as_ref().filter(|_| d == today) {
        v.push(("g1", format!("Prossimo: {g}"), "5 domande e il piano va avanti.".into(), "obiettivo"));
        v.push(("g2", format!("{g}, 5 domande"), "È il primo del piano di oggi.".into(), "obiettivo"));
        v.push(("g3", "Il piano di oggi è pronto".into(), format!("Si comincia da {g}."), "obiettivo"));
    }
    let i = (d - today).num_days().max(0) as usize;
    let due = f.due.get(i).or(f.due.last()).copied().unwrap_or(0);
    if due > 0 {
        let ready = if due == 1 { "1 carta pronta".into() } else { format!("{due} carte pronte") };
        let sub = if due > 5 { "Comincia da 5." } else { "Due minuti e sono fatte." };
        v.push(("c1", format!("{ready} da ripassare"), sub.into(), "carte"));
        if !f.card.is_empty() && f.card.chars().count() <= 60 {
            v.push(("c2", f.card.clone(), "La risposta è tra le tue carte.".into(), "carte"));
        }
    }
    let (wrong, on) = &f.wrong;
    if *wrong > 0 {
        let n = (*wrong).min(5);
        v.push((
            "e1",
            format!("{} che avevi sbagliato", some(n, "domanda", "domande")),
            "Vediamo se ora tornano.".into(),
            "errori",
        ));
        if !on.is_empty() {
            v.push(("e2", format!("Rivincita su {on}"), "Domande già sbagliate una volta.".into(), "errori"));
        }
    }
    let near = |(name, day, ..): &(String, Option<NaiveDate>, String, Option<NaiveDate>)| {
        let k = (day.as_ref()?.to_owned() - d).num_days();
        (2..=EXAM_NEAR).contains(&k).then(|| (k, name.clone()))
    };
    if let Some((k, name)) = f.exams.iter().filter_map(near).min() {
        v.push(("x1", format!("{name} tra {k} giorni"), "Oggi 5 domande.".into(), "cinque"));
    }
    if let Some((meal, _)) = MEALS.iter().find(|m| m.1 == at) {
        v.push(("m0", format!("{meal}: 5 domande"), "Come avevi deciso tu.".into(), "cinque"));
    }
    v.push(("m1", "5 domande miste".into(), "Poi puoi anche smettere.".into(), "cinque"));
    v.push(("m2", "Un giro veloce?".into(), "5 domande, già pronte.".into(), "cinque"));
    v
}

/// La lista degli avvisi da `now` in poi. `used`: quando si è usata ogni frase.
pub fn plan(
    n: &Nudge,
    f: &Facts,
    now: NaiveDateTime,
    usual: Option<NaiveTime>,
    used: &BTreeMap<String, String>,
) -> Vec<Call> {
    let today = now.date();
    let mut out: Vec<Call> = Vec::new();
    let mut put = |d: NaiveDate, (hour, minute): (u32, u32), kind: &str, p: (&str, String, String, &str)| {
        let c = Call {
            date: d.to_string(),
            hour,
            minute,
            kind: kind.into(),
            title: p.1,
            text: p.2,
            open: p.3.into(),
            id: p.0.into(),
        };
        if c.at().is_some_and(|t| t > now && !quiet(t.time())) {
            out.push(c);
        }
    };
    let at = hour(n, usual);
    // le date: per tutti i livelli, al posto del richiamo. Il giorno dell'esame, silenzio
    let mut taken: Vec<NaiveDate> = f.exams.iter().filter_map(|e| e.1).collect();
    for (name, day, time, enroll) in f.exams.iter().filter(|_| !n.no_dates) {
        if let Some((e, d)) = enroll.map(|e| (e, e - Duration::days(ENROLL))).filter(|(_, d)| !taken.contains(d)) {
            let title = format!("{name}: iscrizioni fino a {}", WEEK[chrono::Datelike::weekday(&e) as usize]);
            put(d, at, "data", ("d1", title, "Data scritta da te.".into(), ""));
            taken.push(d);
        }
        if let Some(d) = day.map(|d| d - Duration::days(1)) {
            let clock = if time.is_empty() { String::new() } else { format!(", alle {time}") };
            let text = "Stasera solo un ripasso leggero.".to_string();
            put(d, hhmm(18 * 60), "data", ("d2", format!("Domani c'è {name}{clock}"), text, ""));
            taken.push(d);
        }
    }
    if n.on(Voice::Notify) && n.level != Level::Calm {
        let hooked = n.level == Level::Hooked;
        let kind = if hooked { "evidenza" } else { "richiamo" };
        let days: &[i64] = if hooked { &HOOKED } else { &NORMAL };
        let mut used: BTreeMap<String, NaiveDate> =
            used.iter().filter_map(|(k, d)| Some((k.clone(), d.parse().ok()?))).collect();
        let mut pick = |d: NaiveDate| {
            let v = phrases(&n.at, f, today, d);
            let age = |id: &str| used.get(id).map_or(i64::MAX, |x| (d - *x).num_days());
            let i = v
                .iter()
                .position(|p| age(p.0) >= AGAIN)
                .unwrap_or_else(|| (0..v.len()).rev().max_by_key(|i| age(v[*i].0)).unwrap_or(0));
            used.insert(v[i].0.to_string(), d);
            v.into_iter().nth(i).unwrap_or_default()
        };
        // oggi, se non si è ancora cominciato, e poi i giorni che vengono; un riposo o una data
        // spostano al primo giorno buono dopo
        let free = |d: &NaiveDate| !n.rests(*d) && !taken.contains(d);
        let mut last = today - Duration::days(1);
        let first = (!f.today && free(&today)).then_some(today);
        if let Some(d) = first {
            put(d, at, kind, pick(d));
            last = d;
        }
        for k in days {
            let from = (today + Duration::days(*k)).max(last + Duration::days(1));
            let Some(d) = from.iter_days().take(30).find(free) else { break };
            last = d;
            if Some(k) == days.last() {
                let text = "Le tue domande restano qui, quando vuoi.".to_string();
                put(d, at, kind, ("z", "Da domani non ti scrivo più".into(), text, "cinque"));
            } else {
                put(d, at, kind, pick(d));
            }
        }
        // la sera, in «Agganciami»: se la serie o il piano sono ancora aperti
        let (days, safe) = f.streak;
        if hooked && n.on(Voice::Streak) && days > 0 {
            for (d, open) in [(today, !safe), (today + Duration::days(1), safe)] {
                if open && free(&d) && at.0 * 60 + at.1 + 60 <= EVENING.0 * 60 + EVENING.1 {
                    let odd = chrono::Datelike::num_days_from_ce(&d) % 2 == 1;
                    let p = if odd {
                        (
                            "s1",
                            format!("Serie di {}", some(days as usize, "giorno", "giorni")),
                            "5 domande e oggi conta.".into(),
                        )
                    } else {
                        (
                            "s2",
                            format!("Il giorno {} è a {DAY_UNITS} domande", days + 1),
                            format!("La serie è a {days}."),
                        )
                    };
                    put(d, EVENING, kind, (p.0, p.1, p.2, "cinque"));
                }
            }
        } else if let Some(g) = f.goal.as_ref().filter(|_| hooked && free(&today)) {
            put(
                today,
                EVENING,
                kind,
                ("s3", format!("Il piano è a {g}"), "5 domande e va avanti.".into(), "obiettivo"),
            );
        }
    }
    out.sort_by_key(|c| (c.date.clone(), c.hour, c.minute));
    out
}

/// Le frasi che potrebbero essere già uscite dalla lista `old`, da aggiungere a `used`.
pub fn spent(old: &[Call], used: &mut BTreeMap<String, String>, now: NaiveDateTime) {
    for c in old.iter().filter(|c| c.at().is_some_and(|t| t <= now)) {
        used.insert(c.id.clone(), c.date.clone());
    }
    let keep = now.date() - Duration::days(AGAIN * 2);
    used.retain(|_, d| d.parse::<NaiveDate>().is_ok_and(|d| d >= keep));
}

/// L'avviso da mostrare adesso: l'ultimo scattato, da meno di 3 ore e mai nel silenzio.
pub fn due(list: &[Call], now: NaiveDateTime) -> Option<&Call> {
    let fresh = |c: &&Call| c.at().is_some_and(|t| t <= now && now - t < Duration::hours(3));
    list.iter().filter(fresh).max_by_key(|c| c.at()).filter(|_| !quiet(now.time()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // 11 gennaio 2027: lunedì
    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2027, 1, d).unwrap().and_hms_opt(h, m, 0).unwrap()
    }
    fn facts() -> Facts {
        Facts { due: vec![3, 7, 12], wrong: (9, "Ottica".into()), ..Default::default() }
    }
    fn days(v: &[Call]) -> Vec<u32> {
        v.iter().map(|c| c.date[8..].parse().unwrap()).collect()
    }
    fn normal() -> Nudge {
        let mut n = Nudge::default();
        n.set_level(Level::Normal);
        n
    }

    #[test]
    fn usual_hour_is_the_middle_one() {
        let v = [at(4, 9, 0), at(5, 17, 40), at(6, 17, 30), at(6, 21, 0), at(7, 18, 0), at(8, 1, 0)];
        assert_eq!(usual(&v[..3]), None, "tre giorni non bastano");
        assert_eq!(usual(&v), Some(at(1, 17, 40).time()));
        assert_eq!(hour(&normal(), usual(&v)), (18, 10));
        assert_eq!(hour(&normal(), None), UNKNOWN);
        // mai nel silenzio
        assert_eq!(hour(&normal(), Some(at(1, 22, 50).time())), (21, 30));
        assert_eq!(hour(&normal(), Some(at(1, 5, 0).time())), (7, 30));
        let n = Nudge { at: "9:15".into(), ..normal() };
        assert_eq!(hour(&n, usual(&v)), (9, 15));
    }

    #[test]
    fn once_a_day_then_silence() {
        let v = plan(&normal(), &facts(), at(11, 10, 0), None, &Default::default());
        // oggi, poi i giorni 1, 2, 3, 5 e 7 dopo; il 16 e il 17 riposo: si slitta al 18
        assert_eq!(days(&v), [11, 12, 13, 14, 18, 19]);
        assert_eq!(v.last().unwrap().title, "Da domani non ti scrivo più");
        assert!(v.iter().all(|c| c.kind == "richiamo" && (c.hour, c.minute) == UNKNOWN));
        // nessuna frase due volte, finché ce n'è
        let mut ids: Vec<_> = v.iter().map(|c| &c.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), 6);
        // già studiato: si comincia da domani
        let f = Facts { today: true, ..facts() };
        assert_eq!(days(&plan(&normal(), &f, at(11, 10, 0), None, &Default::default()))[0], 12);
        // l'ora è passata: niente per oggi
        assert_eq!(days(&plan(&normal(), &facts(), at(11, 15, 0), None, &Default::default()))[0], 12);
    }

    #[test]
    fn calm_or_off_only_dates() {
        let mut f = facts();
        let exam = NaiveDate::from_ymd_opt(2027, 1, 20).unwrap();
        f.exams = vec![("Biologia".into(), Some(exam), "9:00".into(), Some(exam - Duration::days(5)))];
        let mut n = Nudge::default();
        n.set_level(Level::Calm);
        let v = plan(&n, &f, at(11, 10, 0), None, &Default::default());
        assert_eq!(days(&v), [12, 19]);
        assert_eq!(v[0].title, "Biologia: iscrizioni fino a venerdì");
        assert_eq!(v[1].title, "Domani c'è Biologia, alle 9:00");
        assert!(v.iter().all(|c| c.kind == "data"));
        // con i richiami: le date prendono il loro posto, il giorno dell'esame niente
        let v = plan(&normal(), &f, at(11, 10, 0), None, &Default::default());
        assert_eq!(v.iter().filter(|c| c.date.ends_with("12")).count(), 1);
        assert!(!v.iter().any(|c| c.date.ends_with("20")));
    }

    #[test]
    fn hooked_also_in_the_evening_two_at_most() {
        let f = Facts { streak: (6, false), goal: Some("Acidi e basi".into()), ..facts() };
        let v = plan(&Nudge::default(), &f, at(11, 10, 0), None, &Default::default());
        let today: Vec<&Call> = v.iter().filter(|c| c.date.ends_with("11")).collect();
        assert_eq!(today.len(), 2);
        assert_eq!((today[0].title.as_str(), today[0].open.as_str()), ("Prossimo: Acidi e basi", "obiettivo"));
        assert_eq!((today[1].hour, today[1].minute), EVENING);
        // il piano di oggi non si nomina domani
        assert!(!v.iter().skip(2).any(|c| c.title.contains("Acidi")));
        // oggi conta già: la sera si parla solo domani
        let f = Facts { streak: (7, true), today: true, ..facts() };
        let v = plan(&Nudge::default(), &f, at(11, 10, 0), None, &Default::default());
        let evening: Vec<&Call> = v.iter().filter(|c| (c.hour, c.minute) == EVENING).collect();
        assert_eq!(evening.len(), 1);
        assert!(evening[0].date.ends_with("12"));
        for d in 11..31 {
            assert!(v.iter().filter(|c| c.date.ends_with(&d.to_string())).count() <= 2);
        }
    }

    #[test]
    fn phrases_do_not_come_back_and_due_respects_the_quiet() {
        let mut used = BTreeMap::new();
        let a = plan(&normal(), &facts(), at(11, 10, 0), None, &used);
        spent(&a, &mut used, at(12, 10, 0));
        assert_eq!(used.len(), 1);
        let b = plan(&normal(), &facts(), at(12, 10, 0), None, &used);
        assert_ne!(a[0].id, b[0].id);
        assert!(due(&a, at(11, 13, 59)).is_none());
        assert_eq!(due(&a, at(11, 14, 40)), Some(&a[0]));
        assert!(due(&a, at(11, 17, 1)).is_none());
        let late = [Call { hour: 21, minute: 30, date: "2027-01-11".into(), ..Default::default() }];
        assert!(due(&late, at(11, 22, 30)).is_some() && due(&late, at(11, 23, 0)).is_none());
    }
}
