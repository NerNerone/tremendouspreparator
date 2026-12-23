//! «Quanto vuoi essere spinto»: il livello scelto da ognuno, le voci che accende, i giorni di
//! riposo e la serie di giorni di studio. Tutto si cambia nelle Impostazioni.

use crate::content::Content;
use crate::model::QKind;
use crate::progress::{Attempt, History};
use crate::select::{self, Scope};
use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// studi per conto tuo: niente gara, serie, avvisi; gli altri non ti vedono studiare
    Calm,
    Normal,
    #[default]
    #[serde(other)]
    Hooked,
}

/// Le voci che il livello accende, ognuna cambiabile a mano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voice {
    /// gara e classifica; spenta, gli altri non ti vedono studiare
    Race,
    Streak,
    /// il mezzo di ieri in pista
    Ghost,
    Notify,
    /// l'attesa prima di aprire i social (Android)
    Toll,
}

pub const VOICES: [Voice; 5] = [Voice::Race, Voice::Streak, Voice::Ghost, Voice::Notify, Voice::Toll];

/// App col pedaggio finché non le si sceglie: Instagram e TikTok (i due nomi che ha su Android).
pub const TOLL_APPS: [&str; 3] = ["com.instagram.android", "com.zhiliaoapp.musically", "com.ss.android.ugc.trill"];

/// App tra cui scegliere il pedaggio, con i loro nomi su Android.
pub const TOLL_CHOICES: [(&str, &[&str]); 6] = [
    ("Instagram", &["com.instagram.android"]),
    ("TikTok", &["com.zhiliaoapp.musically", "com.ss.android.ugc.trill"]),
    ("YouTube", &["com.google.android.youtube"]),
    ("Facebook", &["com.facebook.katana"]),
    ("X", &["com.twitter.android"]),
    ("Snapchat", &["com.snapchat.android"]),
];
/// Al massimo tante app col pedaggio.
pub const TOLL_MAX: usize = 3;

/// Silenzio, per tutto: niente avvisi, inviti, «Ancora 5», pedaggio.
pub fn quiet(t: NaiveTime) -> bool {
    t.hour() >= 23 || (t.hour(), t.minute()) < (7, 30)
}

/// Quanto si è avanti (o indietro) rispetto a ieri a quest'ora, in giri.
pub fn ghost_line(today: f64, then: f64) -> String {
    let d = ((today - then) / crate::score::LAP_PTS) as i64;
    match d {
        0 => "Pari con ieri".into(),
        1 => "+1 giro su ieri".into(),
        -1 => "−1 giro su ieri".into(),
        d if d > 0 => format!("+{d} giri su ieri"),
        d => format!("−{} giri su ieri", -d),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Nudge {
    #[serde(default)]
    pub level: Level,
    /// voci cambiate a mano rispetto al livello, nell'ordine di [`VOICES`]
    #[serde(default)]
    pub own: [Option<bool>; 5],
    /// giorni di riposo (0 = lunedì … 6 = domenica): la serie non si spezza, niente avvisi né
    /// pedaggio
    #[serde(default = "d_rest")]
    pub rest: Vec<u8>,
    /// da che ora «Studia ora» propone il giro della sera, "HH:MM"; vuota = mai
    #[serde(default = "d_evening")]
    pub evening: String,
    /// ora del richiamo scelta a mano, "HH:MM"; vuota = la trova l'app dalle abitudini
    #[serde(default)]
    pub at: String,
    /// «Quando ti ricordo di studiare?» già chiesto (o ora già scelta)
    #[serde(default)]
    pub asked: bool,
    /// spente anche le date d'esame e d'iscrizione
    #[serde(default)]
    pub no_dates: bool,
    /// i quattro promemoria di una volta sono già diventati questi
    #[serde(default)]
    pub moved: bool,
    /// ultimo giorno col giro della sera fatto, "AAAA-MM-GG"
    #[serde(default)]
    pub evening_done: String,
    /// app col pedaggio (nomi dei pacchetti Android)
    #[serde(default = "d_toll")]
    pub toll_apps: Vec<String>,
}

fn d_rest() -> Vec<u8> {
    vec![5, 6]
}
fn d_evening() -> String {
    "21:00".into()
}
fn d_toll() -> Vec<String> {
    TOLL_APPS.iter().map(|a| a.to_string()).collect()
}

impl Default for Nudge {
    fn default() -> Self {
        Nudge {
            level: Level::default(),
            own: [None; 5],
            rest: d_rest(),
            evening: d_evening(),
            at: String::new(),
            asked: false,
            no_dates: false,
            moved: false,
            evening_done: String::new(),
            toll_apps: d_toll(),
        }
    }
}

impl Nudge {
    /// Cosa accende il livello da solo.
    fn preset(level: Level, v: Voice) -> bool {
        match level {
            Level::Calm => false,
            Level::Normal => matches!(v, Voice::Race | Voice::Streak | Voice::Notify),
            Level::Hooked => true,
        }
    }

    pub fn on(&self, v: Voice) -> bool {
        self.own[v as usize].unwrap_or_else(|| Self::preset(self.level, v))
    }

    /// Chi aveva i promemoria spenti li ritrova spenti; chi aveva cambiato gli orari tiene il primo
    /// acceso. `true` se c'è da salvare.
    pub fn adopt(&mut self, enabled: bool, times: &[String], off: &[String]) -> bool {
        if self.moved {
            return false;
        }
        self.moved = true;
        if !enabled {
            self.set(Voice::Notify, false);
        } else if !times.is_empty() && (times != crate::reminder::DEFAULT_TIMES || !off.is_empty()) {
            self.at = times.iter().find(|t| !off.contains(t)).cloned().unwrap_or_default();
            self.asked = !self.at.is_empty();
        }
        true
    }

    /// Una voce cambiata a mano (uguale al livello: torna a seguirlo).
    pub fn set(&mut self, v: Voice, on: bool) {
        self.own[v as usize] = (on != Self::preset(self.level, v)).then_some(on);
    }

    /// Un livello scelto riporta tutte le voci ai suoi valori.
    pub fn set_level(&mut self, level: Level) {
        self.level = level;
        self.own = [None; 5];
    }

    pub fn rests(&self, d: NaiveDate) -> bool {
        self.rest.contains(&(d.weekday().num_days_from_monday() as u8))
    }

    /// È l'ora del giro della sera (fino al silenzio del mattino).
    pub fn is_evening(&self, t: NaiveTime) -> bool {
        let Some((h, m)) = crate::reminder::parse_time(&self.evening) else { return false };
        (t.hour(), t.minute()) >= (h, m) || t.hour() < 4
    }

    pub fn has_toll(&self, i: usize) -> bool {
        TOLL_CHOICES.get(i).is_some_and(|(_, p)| p.iter().any(|p| self.toll_apps.iter().any(|a| a == p)))
    }

    /// Mette o toglie un'app dal pedaggio; `false` se ce ne sono già [`TOLL_MAX`].
    pub fn toll_toggle(&mut self, i: usize) -> bool {
        let Some((_, names)) = TOLL_CHOICES.get(i) else { return false };
        if self.has_toll(i) {
            self.toll_apps.retain(|a| !names.contains(&a.as_str()));
        } else if (0..TOLL_CHOICES.len()).filter(|k| self.has_toll(*k)).count() >= TOLL_MAX {
            return false;
        } else {
            self.toll_apps.extend(names.iter().map(|n| n.to_string()));
        }
        true
    }

    /// Il pedaggio vale adesso.
    pub fn toll_now(&self, day: NaiveDate, t: NaiveTime) -> bool {
        self.on(Voice::Toll) && !self.toll_apps.is_empty() && !self.rests(day) && !quiet(t)
    }
}

/// Il giro della sera: finisce a 8 minuti o a 10 cose, quello che arriva prima.
pub const EVENING_SECS: u64 = 8 * 60;
pub const EVENING_MAX: usize = 10;

/// Giorno del giro della sera: fino alle 4 è ancora quello di ieri.
pub fn evening_day(now: chrono::NaiveDateTime) -> NaiveDate {
    (now - chrono::Duration::hours(4)).date()
}

/// Che cosa c'è nel giro della sera: le carte in scadenza e poi gli errori, prima quelli da
/// scrivere (ricordare rende più che riconoscere). Con poca roba si aggiungono completamenti.
pub fn evening(content: &Content, h: &History, now: DateTime<Utc>) -> (Vec<String>, Vec<String>) {
    let cards = select::flashcards(content, h, &Scope::All, now, EVENING_MAX, 0);
    let fill = |id: &String| content.question(id).is_some_and(|q| q.kind == QKind::Fill);
    let mut quiz = select::review(content, h, &Scope::All, EVENING_MAX * 5);
    quiz.sort_by_key(|id| !fill(id));
    quiz.truncate(EVENING_MAX - cards.len());
    if cards.len() + quiz.len() < DAY_UNITS as usize {
        let more = select::practice_where(content, h, |q| q.kind == QKind::Fill, EVENING_MAX);
        let room = DAY_UNITS as usize - cards.len() - quiz.len();
        let more: Vec<String> = more.into_iter().filter(|id| !quiz.contains(id)).take(room).collect();
        quiz.extend(more);
    }
    (cards, quiz)
}

/// Risposte (o carte) che salvano la giornata.
pub const DAY_UNITS: u32 = 5;
/// In pista senza domande (libro, appunti): ogni tanti minuti valgono una risposta.
pub const UNIT_MINUTES: u64 = 5;
/// Giorni saltati che si possono recuperare in un mese.
pub const REPAIRS: u32 = 2;
/// Una carta girata prima è stata solo sfogliata.
const CARD_SECS: u32 = 3;
/// Da quando vale la regola delle 5 risposte: prima basta aver studiato, così nessuno perde giorni.
const SINCE: (i32, u32, u32) = (2026, 12, 24);

/// Quanto vale ogni giorno per la serie: risposte pensate (tutte, tranne le sbagliate di fretta) e
/// carte guardate davvero.
pub fn units(content: &Content, h: &History) -> HashMap<NaiveDate, u32> {
    let mut out: HashMap<NaiveDate, u32> = HashMap::new();
    let mut add = |a: &Attempt| *out.entry(a.at.with_timezone(&Local).date_naive()).or_default() += 1;
    for (id, atts) in &h.questions {
        let min = content.question(id).map_or(0.0, crate::pace::threshold);
        // `secs` 0: tempo non misurato (sessioni vecchie)
        atts.iter()
            .filter(|a| !a.skipped && (a.score > 0.0 || a.dontknow || a.secs == 0 || a.secs as f64 >= min))
            .for_each(&mut add);
    }
    h.cards.values().flatten().chain(&h.drill).filter(|a| a.secs == 0 || a.secs >= CARD_SECS).for_each(add);
    out
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    Empty,
    Done,
    /// saltato e poi recuperato
    Fixed,
    Rest,
    Missed,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Streak {
    /// giorni di fila (se ieri è saltato ma si può recuperare: quelli di prima)
    pub days: u32,
    pub record: u32,
    /// quanto vale oggi (vedi [`units`])
    pub today: u32,
    /// giorno saltato che si può ancora recuperare, facendo oggi il doppio
    pub missed: Option<NaiveDate>,
    /// recuperi rimasti questo mese
    pub repairs: u32,
    /// questa settimana, da lunedì
    pub week: [Mark; 7],
}

impl Streak {
    pub fn today_done(&self) -> bool {
        self.today >= DAY_UNITS
    }

    /// Risposte che mancano: a oggi, o a recuperare anche ieri.
    pub fn left(&self) -> u32 {
        (if self.missed.is_some() { DAY_UNITS * 2 } else { DAY_UNITS }).saturating_sub(self.today)
    }
}

/// La serie a `today`. `units` come da [`units`], `secs` i secondi di cronometro di un giorno.
/// I riposi non la spezzano e non l'allungano, ma studiare di riposo conta. Un giorno saltato si
/// recupera il giorno buono dopo, con altre [`DAY_UNITS`] risposte, [`REPAIRS`] volte al mese.
pub fn streak(
    n: &Nudge,
    units: &HashMap<NaiveDate, u32>,
    secs: impl Fn(NaiveDate) -> u64,
    first: NaiveDate,
    today: NaiveDate,
) -> Streak {
    let since = NaiveDate::from_ymd_opt(SINCE.0, SINCE.1, SINCE.2).unwrap_or_default();
    let monday = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
    let mut s = Streak::default();
    // la serie prima di un giorno saltato, ancora da recuperare
    let mut hole: Option<(NaiveDate, u32)> = None;
    let mut month = (0, 0);
    for d in first.min(monday).iter_days().take_while(|d| *d <= today) {
        if month != (d.year(), d.month()) {
            month = (d.year(), d.month());
            s.repairs = REPAIRS;
        }
        let t = secs(d);
        let mut u = units.get(&d).copied().unwrap_or(0).max((t / 60 / UNIT_MINUTES) as u32);
        if d < since && (t > 0 || u > 0) {
            u = u.max(DAY_UNITS);
        }
        let mut mark = |d: NaiveDate, m: Mark| {
            if let Some(x) = usize::try_from((d - monday).num_days()).ok().and_then(|i| s.week.get_mut(i)) {
                *x = m;
            }
        };
        if u >= DAY_UNITS {
            mark(d, Mark::Done);
            match hole.take() {
                Some((h, before)) if s.repairs > 0 && u >= DAY_UNITS * 2 => {
                    mark(h, Mark::Fixed);
                    s.repairs -= 1;
                    s.days = before + 2;
                }
                // oggi c'è ancora tempo
                Some(x) if d == today && s.repairs > 0 => {
                    hole = Some(x);
                    s.days = 1;
                }
                Some(_) => s.days = 1,
                None => s.days += 1,
            }
            s.record = s.record.max(s.days);
        } else if n.rests(d) {
            mark(d, Mark::Rest);
        } else if d < today {
            mark(d, Mark::Missed);
            hole = (hole.is_none() && s.days > 0).then_some((d, s.days));
            s.days = 0;
        }
        if d == today {
            s.today = u;
        }
    }
    // i riposi che vengono, questa settimana
    for i in 0..7 {
        let d = monday + chrono::Duration::days(i);
        if d > today && n.rests(d) {
            s.week[i as usize] = Mark::Rest;
        }
    }
    if let Some((d, before)) = hole.filter(|_| s.repairs > 0) {
        s.missed = Some(d);
        if s.today < DAY_UNITS {
            s.days = before;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, m, d).unwrap()
    }

    /// Serie con le risposte di ogni giorno a partire da lunedì 4 gennaio 2027.
    fn run(units: &[u32]) -> Streak {
        let map = units.iter().enumerate().map(|(i, n)| (day(1, 4 + i as u32), *n)).collect();
        streak(&Nudge::default(), &map, |_| 0, day(1, 4), day(1, 3 + units.len() as u32))
    }

    #[test]
    fn levels_and_voices() {
        let mut n = Nudge::default();
        assert_eq!(n.level, Level::Hooked);
        assert!(VOICES.iter().all(|v| n.on(*v)));
        n.set(Voice::Toll, false);
        assert!(!n.on(Voice::Toll) && n.on(Voice::Notify));
        n.set(Voice::Toll, true);
        assert_eq!(n.own, [None; 5]);
        n.set_level(Level::Normal);
        assert_eq!(VOICES.map(|v| n.on(v)), [true, true, false, true, false]);
        n.set(Voice::Ghost, true);
        n.set_level(Level::Calm);
        assert!(VOICES.iter().all(|v| !n.on(*v)));
        // un file di una versione che non lo conosce, o vuoto
        assert_eq!(serde_json::from_str::<Nudge>("{}").unwrap(), Nudge::default());
        assert_eq!(serde_json::from_str::<Nudge>(r#"{"level":"calm"}"#).unwrap().level, Level::Calm);
        assert_eq!(serde_json::from_str::<Nudge>(r#"{"level":"boh"}"#).unwrap().level, Level::Hooked);
    }

    #[test]
    fn quiet_evening_and_toll() {
        let t = |h, m| NaiveTime::from_hms_opt(h, m, 0).unwrap();
        assert!(quiet(t(23, 0)) && quiet(t(2, 0)) && quiet(t(7, 29)));
        assert!(!quiet(t(7, 30)) && !quiet(t(22, 59)));
        let mut n = Nudge::default();
        assert!(n.is_evening(t(21, 0)) && n.is_evening(t(0, 30)) && !n.is_evening(t(20, 59)));
        // 6 gennaio 2027: mercoledì; 9 e 10: sabato e domenica
        assert!(n.toll_now(day(1, 6), t(15, 0)));
        assert!(!n.toll_now(day(1, 6), t(23, 30)));
        assert!(!n.toll_now(day(1, 9), t(15, 0)) && !n.toll_now(day(1, 10), t(15, 0)));
        assert!(n.has_toll(0) && n.has_toll(1) && !n.has_toll(2));
        assert!(n.toll_toggle(2) && !n.toll_toggle(3), "al massimo tre");
        assert!(n.toll_toggle(1) && !n.has_toll(1) && n.toll_apps.len() == 2, "TikTok ha due nomi");
        n.toll_apps.clear();
        assert!(!n.toll_now(day(1, 6), t(15, 0)));
        n.evening.clear();
        assert!(!n.is_evening(t(22, 0)));
    }

    #[test]
    fn evening_round_cards_then_errors_to_write() {
        let syl = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/esempio/content/syllabus.json"
        ))
        .unwrap();
        let q = |id: String, fill: bool| {
            let k = if fill {
                r#""type":"fill","text":"____","answers":["x"]"#
            } else {
                r#""type":"mcq","text":"?","options":["x","y"],"answer":0"#
            };
            format!(r#"{{"id":"{id}","topic":"mat-u1-t1",{k}}}"#)
        };
        let qs: Vec<String> = (0..20).map(|i| q(format!("q{i}"), i % 4 == 0)).collect();
        let file = format!(r#"{{"schema":1,"questions":[{}]}}"#, qs.join(","));
        let c = Content::from_files([("content/syllabus.json", syl.as_str()), ("content/questions/t.json", &file)]);
        let now = Utc::now();
        // niente da ripassare: bastano 5 completamenti
        let mut h = History::default();
        let (cards, quiz) = evening(&c, &h, now);
        assert!(cards.is_empty());
        assert_eq!(quiz.len(), 5);
        // tanti errori: al massimo 10, prima quelli da scrivere
        for i in 0..20 {
            h.questions.insert(format!("q{i}"), vec![Attempt::default()]);
            h.last_wrong.insert(format!("q{i}"));
        }
        let quiz = evening(&c, &h, now).1;
        assert_eq!(quiz.len(), EVENING_MAX);
        assert!(quiz[..5].iter().all(|id| id[1..].parse::<u32>().unwrap() % 4 == 0), "{quiz:?}");
        // dopo mezzanotte è ancora il giro di ieri
        let at = |d, h| day(1, d).and_hms_opt(h, 30, 0).unwrap();
        assert_eq!(evening_day(at(5, 1)), day(1, 4));
        assert_eq!(evening_day(at(5, 22)), day(1, 5));
    }

    #[test]
    fn five_answers_keep_the_streak() {
        let s = run(&[5, 7, 5]);
        assert_eq!((s.days, s.today_done(), s.missed), (3, true, None));
        // oggi ancora a metà: la serie è quella di ieri
        let s = run(&[5, 7, 3]);
        assert_eq!((s.days, s.today_done(), s.left()), (2, false, 2));
        // aprire un quiz non basta
        assert_eq!(run(&[1, 1, 1]).days, 0);
    }

    #[test]
    fn rest_days_do_not_break_it() {
        // da lunedì a venerdì, riposo sabato e domenica, lunedì
        let s = run(&[5, 5, 5, 5, 5, 0, 0, 5]);
        assert_eq!((s.days, s.missed), (6, None));
        // studiare di riposo conta
        assert_eq!(run(&[5, 5, 5, 5, 5, 6, 0, 5]).days, 7);
        let s = run(&[5, 5, 5, 5, 5, 0]);
        use Mark::*;
        assert_eq!(s.week, [Done, Done, Done, Done, Done, Rest, Rest]);
        assert_eq!(s.days, 5);
    }

    #[test]
    fn a_missed_day_can_be_repaired() {
        let s = run(&[5, 5, 0, 0, 0]);
        assert_eq!((s.days, s.missed), (0, None), "due saltati: si riparte");
        let s = run(&[5, 5, 0]);
        assert_eq!((s.days, s.missed), (2, None), "oggi non è ancora saltato");
        let s = run(&[5, 5, 0, 3]);
        assert_eq!((s.days, s.missed, s.left()), (2, Some(day(1, 6)), 7));
        let s = run(&[5, 5, 0, 5]);
        assert_eq!((s.days, s.missed, s.left()), (1, Some(day(1, 6)), 5));
        let s = run(&[5, 5, 0, 10]);
        assert_eq!((s.days, s.missed, s.repairs), (4, None, 1));
        assert_eq!(s.week[2], Mark::Fixed);
        // non recuperato in tempo
        assert_eq!(run(&[5, 5, 0, 5, 5]).days, 2);
        // il venerdì saltato si recupera il lunedì, dopo i riposi
        assert_eq!(run(&[5, 5, 5, 5, 0, 0, 0, 10]).days, 6);
    }

    #[test]
    fn two_repairs_a_month() {
        let s = run(&[5, 0, 10, 0, 10, 0, 0, 5, 0, 10]);
        assert_eq!((s.repairs, s.days), (0, 1), "il terzo no");
        assert_eq!(s.record, 6);
        let s = run(&[5, 0, 10, 0, 10, 0, 0, 5, 0, 4]);
        assert_eq!((s.days, s.missed), (0, None));
    }

    #[test]
    fn book_time_and_old_days_count() {
        let none = HashMap::new();
        let n = Nudge::default();
        // 25 minuti in pista sul libro
        let s = streak(&n, &none, |_| 25 * 60, day(1, 4), day(1, 6));
        assert_eq!(s.days, 3);
        assert_eq!(streak(&n, &none, |_| 24 * 60, day(1, 4), day(1, 6)).days, 0);
        // prima della regola bastava aver studiato
        let old = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let s = streak(&n, &none, |d| if d < day(1, 1) { 60 } else { 0 }, old, old + chrono::Duration::days(2));
        assert_eq!(s.days, 3);
    }

    #[test]
    fn the_four_reminders_become_one() {
        let v = |x: &[&str]| x.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        let four = v(&crate::reminder::DEFAULT_TIMES);
        let mut n = Nudge::default();
        assert!(n.adopt(true, &four, &[]) && n.on(Voice::Notify) && n.at.is_empty() && !n.asked);
        assert!(!n.adopt(false, &four, &[]) && n.on(Voice::Notify), "una volta sola");
        let mut n = Nudge::default();
        n.adopt(false, &four, &[]);
        assert!(!n.on(Voice::Notify));
        let mut n = Nudge::default();
        n.adopt(true, &four, &v(&["08:30"]));
        assert_eq!(n.at, "13:45");
        let mut n = Nudge::default();
        n.adopt(true, &v(&["09:10", "20:00"]), &[]);
        assert_eq!((n.at.as_str(), n.asked), ("09:10", true));
    }
}
