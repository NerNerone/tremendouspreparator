//! Agenda: gli esami di chi studia, con o senza pacchetto, gli appelli e le ore libere. Una sola
//! per tutta l'app (non dentro un esame), uguale su tutti i propri dispositivi.
//!
//! Ogni voce porta l'istante dell'ultima modifica e tra due copie vince la più recente, **voce per
//! voce**: un appello cambiato sul telefono e uno sul computer restano tutti e due. Ciò che si
//! cancella lascia un segno (`gone`), così non torna dall'altro dispositivo.
//!
//! Sta in un file a parte: un campo nuovo nei piani lo perderebbe la prima versione vecchia
//! dell'app che li riscrive.

use crate::vfs;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

const FILE: &str = "agenda.json";
/// Le voci cancellate e gli appelli passati si dimenticano dopo tanto.
const KEEP_DAYS: i64 = 400;
/// Limiti per ciò che arriva da un altro dispositivo o da un backup.
const MAX_EXAMS: usize = 200;
const MAX_ITEMS: usize = 500;
const MAX_TEXT: usize = 120;

fn yes() -> bool {
    true
}
fn is_yes(v: &bool) -> bool {
    *v
}
fn is_no(v: &bool) -> bool {
    !*v
}

/// Tipo di prova.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Written,
    Oral,
    Partial,
    /// non detto (o una voce di una versione più nuova)
    #[default]
    #[serde(other)]
    Unset,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Unset => "",
            Kind::Written => "Scritto",
            Kind::Oral => "Orale",
            Kind::Partial => "Parziale",
        }
    }
}

/// Un appello.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Call {
    /// giorno (AAAA-MM-GG); vuoto se non si sa ancora
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// come si chiama («Appello di gennaio», «sessione estiva»)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// ora (HH:MM)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub time: String,
    #[serde(default)]
    pub kind: Kind,
    /// ultimo giorno per iscriversi, scritto da chi studia: l'app non lo calcola
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub enroll: String,
    #[serde(default, skip_serializing_if = "is_no")]
    pub gone: bool,
    #[serde(default)]
    pub at: i64,
}

impl Call {
    pub fn day(&self) -> Option<NaiveDate> {
        day(&self.date)
    }
}

/// Un argomento da spuntare (esami senza pacchetto).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Topic {
    pub name: String,
    /// giorno in cui lo si è spuntato (vuoto: da fare)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub done: String,
    #[serde(default, skip_serializing_if = "is_no")]
    pub gone: bool,
    #[serde(default)]
    pub at: i64,
}

/// Una cosa da fare in un giorno (esami senza pacchetto): minuti di cronometro o una voce da
/// spuntare.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub day: String,
    /// che cosa («Capitolo 4»); vuoto: solo ore
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub minutes: u32,
    #[serde(default, skip_serializing_if = "is_no")]
    pub done: bool,
    #[serde(default, skip_serializing_if = "is_no")]
    pub gone: bool,
    #[serde(default)]
    pub at: i64,
}

/// Un esame. Nome, colore e il resto cambiano insieme (`at`); appelli, argomenti e cose da fare
/// hanno ognuno il suo istante.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Exam {
    pub name: String,
    /// `#RRGGBB`, vuoto = scelto dall'app
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cfu: Option<u32>,
    /// id del pacchetto collegato (vuoto: esame senza pacchetto)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pack: String,
    /// i compagni di squadra vedono il nome (se no, «Studio»)
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub show: bool,
    /// appello a cui si punta (chiave in `calls`); vuoto: il primo che viene
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
    /// giorno in cui lo si è superato (vuoto: ancora da dare)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub passed: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub grade: String,
    #[serde(default, skip_serializing_if = "is_no")]
    pub gone: bool,
    #[serde(default)]
    pub at: i64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub calls: BTreeMap<String, Call>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub topics: BTreeMap<String, Topic>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tasks: BTreeMap<String, Task>,
}

impl Default for Exam {
    fn default() -> Self {
        Exam {
            name: String::new(),
            color: String::new(),
            cfu: None,
            pack: String::new(),
            show: true,
            target: String::new(),
            passed: String::new(),
            grade: String::new(),
            gone: false,
            at: 0,
            calls: BTreeMap::new(),
            topics: BTreeMap::new(),
            tasks: BTreeMap::new(),
        }
    }
}

impl Exam {
    /// La stessa voce senza le liste: è ciò che `at` data.
    fn head(&self) -> Exam {
        Exam { calls: BTreeMap::new(), topics: BTreeMap::new(), tasks: BTreeMap::new(), ..self.clone() }
    }

    /// Appelli non cancellati, dal più vicino; quelli senza giorno in fondo.
    pub fn calls(&self) -> Vec<(&str, &Call)> {
        let mut v: Vec<(&str, &Call)> =
            self.calls.iter().filter(|(_, c)| !c.gone).map(|(k, c)| (k.as_str(), c)).collect();
        v.sort_by_key(|(k, c)| (c.day().is_none(), c.date.clone(), c.time.clone(), k.to_string()));
        v
    }

    /// L'appello a cui si punta: quello scelto finché non passa, se no il primo da `today`.
    pub fn aim(&self, today: NaiveDate) -> Option<(&str, &Call)> {
        let v = self.calls();
        let next = |c: &Call| c.day().is_some_and(|d| d >= today);
        v.iter().find(|(k, c)| *k == self.target && next(c)).or_else(|| v.iter().find(|(_, c)| next(c))).copied()
    }
}

/// Ore libere (minuti) per giorno della settimana, da lunedì: una cifra per tutti gli esami.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Free {
    /// «Automatico»: si torna alla media del cronometro
    #[serde(default, skip_serializing_if = "is_no")]
    pub auto: bool,
    pub minutes: [u32; 7],
    pub at: i64,
}

/// «Lascia così»: un giorno troppo pieno di cui non si vuole più l'avviso, finché i minuti
/// previsti non superano questi.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Accepted {
    pub minutes: u32,
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Agenda {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub exams: BTreeMap<String, Exam>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free: Option<Free>,
    /// giorno → minuti accettati
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub accepted: BTreeMap<String, Accepted>,
}

/// Ora scritta a mano, "HH:MM": «9», «9.30», «14:30». Vuota se non è un'ora.
pub fn clock(s: &str) -> String {
    let mut p = s.trim().split([':', '.', ',', ' ']);
    let num = |x: Option<&str>| x.map_or(Some(0), |x| x.parse::<u32>().ok());
    match (num(p.next()), num(p.next()), p.next()) {
        (Some(h), Some(m), None) if h < 24 && m < 60 && !s.trim().is_empty() => format!("{h:02}:{m:02}"),
        _ => String::new(),
    }
}

pub fn day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

/// `theirs` prende il posto di `mine`? Vince la più recente; a parità una regola fissa, così tutti
/// i dispositivi arrivano allo stesso risultato in qualunque ordine si parlino.
fn newer<T: Serialize>(mine: &T, mine_at: i64, theirs: &T, theirs_at: i64) -> bool {
    let text = |v: &T| serde_json::to_string(v).unwrap_or_default();
    theirs_at > mine_at || (theirs_at == mine_at && text(theirs) > text(mine))
}

fn merge<T: Clone + Serialize>(mine: &mut BTreeMap<String, T>, theirs: &BTreeMap<String, T>, at: fn(&T) -> i64) {
    for (k, t) in theirs {
        if mine.get(k).is_none_or(|m| newer(m, at(m), t, at(t))) {
            mine.insert(k.clone(), t.clone());
        }
    }
}

impl Agenda {
    pub fn load(base: &Path) -> Agenda {
        vfs::read_to_string(&base.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, base: &Path) -> std::io::Result<()> {
        vfs::write(&base.join(FILE), serde_json::to_string(self)?.as_bytes())
    }

    /// Unisce quella di un altro proprio dispositivo (o di un backup). `true` se cambia qualcosa.
    /// Le voci datate nel futuro o fuori misura si scartano.
    pub fn merge(&mut self, other: &Agenda, now: i64) -> bool {
        let before = self.clone();
        let mut o = other.clone();
        o.sanitize(now);
        for (id, t) in &o.exams {
            match self.exams.get_mut(id) {
                None => {
                    self.exams.insert(id.clone(), t.clone());
                }
                Some(m) => {
                    merge(&mut m.calls, &t.calls, |c| c.at);
                    merge(&mut m.topics, &t.topics, |c| c.at);
                    merge(&mut m.tasks, &t.tasks, |c| c.at);
                    if newer(&m.head(), m.at, &t.head(), t.at) {
                        let (calls, topics, tasks) =
                            (std::mem::take(&mut m.calls), std::mem::take(&mut m.topics), std::mem::take(&mut m.tasks));
                        *m = Exam { calls, topics, tasks, ..t.head() };
                    }
                }
            }
        }
        if let Some(f) = o.free {
            if self.free.as_ref().is_none_or(|m| newer(m, m.at, &f, f.at)) {
                self.free = Some(f);
            }
        }
        merge(&mut self.accepted, &o.accepted, |a| a.at);
        *self != before
    }

    fn sanitize(&mut self, now: i64) {
        let limit = now + 86_400;
        let ok = |k: &str, at: i64, texts: &[&str]| {
            !k.is_empty() && k.len() <= 80 && at <= limit && texts.iter().all(|t| t.chars().count() <= MAX_TEXT)
        };
        let date = |d: &str| d.is_empty() || day(d).is_some();
        self.exams.retain(|k, e| ok(k, e.at, &[&e.name, &e.color, &e.pack, &e.target, &e.grade]) && date(&e.passed));
        for e in self.exams.values_mut() {
            e.calls.retain(|k, c| ok(k, c.at, &[&c.label, &c.time]) && date(&c.date) && date(&c.enroll));
            e.topics.retain(|k, t| ok(k, t.at, &[&t.name]) && date(&t.done));
            e.tasks.retain(|k, t| ok(k, t.at, &[&t.name]) && day(&t.day).is_some() && t.minutes <= 1440);
            while e.calls.len() > MAX_ITEMS {
                e.calls.pop_last();
            }
            while e.topics.len() > MAX_ITEMS {
                e.topics.pop_last();
            }
            while e.tasks.len() > MAX_ITEMS {
                e.tasks.pop_last();
            }
        }
        while self.exams.len() > MAX_EXAMS {
            self.exams.pop_last();
        }
        self.free = self.free.take().filter(|f| f.at <= limit && f.minutes.iter().all(|m| *m <= 1440));
        self.accepted.retain(|k, a| day(k).is_some() && a.at <= limit);
        while self.accepted.len() > MAX_ITEMS {
            self.accepted.pop_first();
        }
    }

    /// Dimentica i segni delle cancellazioni e le cose da fare di oltre un anno fa.
    pub fn prune(&mut self, today: NaiveDate, now: i64) {
        let old = now - KEEP_DAYS * 86_400;
        let far = |d: &str| day(d).is_some_and(|d| (today - d).num_days() > KEEP_DAYS);
        self.exams.retain(|_, e| !e.gone || e.at > old);
        for e in self.exams.values_mut() {
            e.calls.retain(|_, c| !(c.gone && c.at < old));
            e.topics.retain(|_, t| !(t.gone && t.at < old));
            e.tasks.retain(|_, t| !(t.gone && t.at < old) && !far(&t.day));
        }
        self.accepted.retain(|d, _| day(d).is_some_and(|d| d >= today));
    }

    /// Esami non cancellati, per nome.
    pub fn exams(&self) -> Vec<(&str, &Exam)> {
        let mut v: Vec<(&str, &Exam)> =
            self.exams.iter().filter(|(_, e)| !e.gone).map(|(k, e)| (k.as_str(), e)).collect();
        v.sort_by_key(|(k, e)| (!e.passed.is_empty(), e.name.to_lowercase(), k.to_string()));
        v
    }

    /// La voce collegata a un pacchetto (se due dispositivi l'hanno collegato a due voci, la prima).
    pub fn by_pack(&self, pack: &str) -> Option<&str> {
        self.exams.iter().find(|(_, e)| !e.gone && !pack.is_empty() && e.pack == pack).map(|(k, _)| k.as_str())
    }

    /// La voce di un pacchetto, creata se manca. La chiave viene dal pacchetto: due dispositivi
    /// che lo installano per conto loro hanno la stessa voce.
    pub fn ensure_pack(&mut self, pack: &str, name: &str) -> String {
        if let Some(k) = self.by_pack(pack) {
            return k.to_string();
        }
        let id = format!("p-{pack}");
        // `at` 0: non copre mai una modifica vera arrivata da un altro dispositivo
        let e = Exam { name: name.to_string(), pack: pack.to_string(), ..Default::default() };
        self.exams.entry(id.clone()).and_modify(|x| x.gone = false).or_insert(e);
        id
    }

    /// Porta nella voce gli appelli scritti nel pacchetto. La chiave è il giorno d'origine: quello
    /// che si è spostato o tolto a mano resta così anche quando il pacchetto si aggiorna, e quelli
    /// spariti dal pacchetto se ne vanno se nessuno li ha toccati.
    pub fn pack_calls(&mut self, id: &str, dates: &[(String, String)]) {
        let Some(e) = self.exams.get_mut(id) else { return };
        let key = |d: &str| format!("p-{d}");
        e.calls.retain(|k, c| !k.starts_with("p-") || c.at > 0 || dates.iter().any(|(_, d)| key(d) == *k));
        for (label, date) in dates.iter().filter(|(_, d)| day(d).is_some()) {
            let c = e.calls.entry(key(date)).or_default();
            if c.at == 0 {
                *c = Call { date: date.clone(), label: label.clone(), ..Default::default() };
            }
        }
    }

    /// Porta nell'agenda le modifiche fatte a una voce aperta in un foglio: solo ciò che è diverso
    /// da com'era all'apertura, così un cambiamento arrivato intanto da un altro dispositivo resta.
    pub fn edit(&mut self, id: &str, orig: &Exam, new: &Exam, now: i64) {
        let e = self.exams.entry(id.to_string()).or_default();
        if e.at == 0 && e.name.is_empty() || orig.head() != new.head() {
            let (calls, topics, tasks) =
                (std::mem::take(&mut e.calls), std::mem::take(&mut e.topics), std::mem::take(&mut e.tasks));
            *e = Exam { calls, topics, tasks, at: now.max(e.at + 1), gone: false, ..new.head() };
        }
        for (k, c) in &new.calls {
            if orig.calls.get(k) != Some(c) {
                let at = e.calls.get(k).map_or(0, |x| x.at);
                e.calls.insert(k.clone(), Call { at: now.max(at + 1), ..c.clone() });
            }
        }
    }

    /// Un esame scritto a mano è quello di un pacchetto: la voce resta la sua (ore, appelli,
    /// colore), quella nata col pacchetto lascia il posto.
    pub fn link(&mut self, id: &str, pack: &str, now: i64) {
        if pack.is_empty() || self.exams.get(id).is_none_or(|e| e.gone || !e.pack.is_empty()) {
            return;
        }
        for (k, e) in self.exams.iter_mut() {
            if k != id && e.pack == pack && !e.gone {
                (e.gone, e.at) = (true, now.max(e.at + 1));
            }
        }
        if let Some(e) = self.exams.get_mut(id) {
            (e.pack, e.at) = (pack.to_string(), now.max(e.at + 1));
        }
    }

    /// Voce a cui vanno le ore segnate con `id`: se è stata sostituita da un'altra collegata allo
    /// stesso pacchetto, quella.
    pub fn resolve<'a>(&'a self, id: &'a str) -> &'a str {
        match self.exams.get(id) {
            Some(e) if e.gone => self.by_pack(&e.pack).unwrap_or(id),
            _ => id,
        }
    }

    /// Il prossimo appello tra tutti gli esami ancora da dare.
    pub fn next_call(&self, today: NaiveDate) -> Option<(&str, &Exam, &Call)> {
        self.exams()
            .into_iter()
            .filter(|(_, e)| e.passed.is_empty())
            .filter_map(|(k, e)| e.aim(today).map(|(_, c)| (k, e, c)))
            .min_by_key(|(k, _, c)| (c.date.clone(), k.to_string()))
    }

    /// Minuti liberi in un giorno: quelli scelti, se no `usual` (la media del cronometro).
    pub fn free_on(&self, d: NaiveDate, usual: Option<[u32; 7]>) -> Option<u32> {
        let i = d.weekday().num_days_from_monday() as usize;
        self.free.as_ref().filter(|f| !f.auto).map(|f| f.minutes[i]).or(usual.map(|u| u[i]))
    }

    /// Minuti di troppo in un giorno con `planned` minuti previsti: 0 se ci stanno, se sono meno di
    /// un quarto d'ora, se le ore libere non si sanno o se si è scelto «Lascia così».
    pub fn over(&self, d: NaiveDate, planned: u32, usual: Option<[u32; 7]>) -> u32 {
        let Some(free) = self.free_on(d, usual) else { return 0 };
        let ok = self.accepted.get(&d.format("%Y-%m-%d").to_string()).is_some_and(|a| planned <= a.minutes);
        let over = planned.saturating_sub(free);
        if ok || over < 15 {
            0
        } else {
            over
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: i64 = 1_800_000_000;

    fn d(s: &str) -> NaiveDate {
        day(s).unwrap()
    }

    fn call(date: &str, at: i64) -> Call {
        Call { date: date.into(), at, ..Default::default() }
    }

    fn base() -> Agenda {
        let mut a = Agenda::default();
        let mut e = Exam { name: "Diritto".into(), at: T, ..Default::default() };
        e.calls.insert("a".into(), call("2027-01-28", T));
        e.calls.insert("b".into(), call("2027-02-20", T));
        a.exams.insert("x1".into(), e);
        a
    }

    #[test]
    fn changes_on_two_devices_both_stay() {
        let (mut phone, mut pc) = (base(), base());
        phone.exams.get_mut("x1").unwrap().calls.insert("a".into(), call("2027-01-29", T + 10));
        let e = pc.exams.get_mut("x1").unwrap();
        e.calls.insert("b".into(), call("2027-02-22", T + 20));
        (e.name, e.at) = ("Diritto privato".into(), T + 5);
        let (p, c) = (phone.clone(), pc.clone());
        assert!(phone.merge(&c, T + 60));
        assert!(pc.merge(&p, T + 60));
        assert_eq!(phone, pc);
        let e = &phone.exams["x1"];
        assert_eq!(
            (e.name.as_str(), &e.calls["a"].date[..], &e.calls["b"].date[..]),
            ("Diritto privato", "2027-01-29", "2027-02-22")
        );
        // di nuovo: niente di nuovo
        assert!(!phone.merge(&c, T + 60));
    }

    #[test]
    fn same_instant_ends_equal_in_any_order() {
        let (mut a, mut b) = (base(), base());
        a.exams.get_mut("x1").unwrap().name = "A".into();
        b.exams.get_mut("x1").unwrap().name = "B".into();
        let (x, y) = (a.clone(), b.clone());
        a.merge(&y, T);
        b.merge(&x, T);
        assert_eq!(a, b);
    }

    #[test]
    fn deleted_things_do_not_come_back() {
        let (mut a, old) = (base(), base());
        let c = a.exams.get_mut("x1").unwrap().calls.get_mut("a").unwrap();
        (c.gone, c.at) = (true, T + 1);
        assert!(!a.merge(&old, T + 5));
        assert_eq!(a.exams["x1"].calls().len(), 1);
        // l'esame intero
        let e = a.exams.get_mut("x1").unwrap();
        (e.gone, e.at) = (true, T + 2);
        a.merge(&old, T + 5);
        assert!(a.exams().is_empty());
        // i segni si dimenticano, molto dopo
        a.prune(d("2029-01-01"), T + 500 * 86_400);
        assert!(a.exams.is_empty());
    }

    #[test]
    fn an_absent_agenda_is_not_an_empty_one() {
        let mut a = base();
        assert!(!a.merge(&Agenda::default(), T));
        assert_eq!(a, base());
    }

    #[test]
    fn bad_entries_from_outside_are_dropped() {
        let mut bad = Agenda::default();
        bad.exams.insert("f".into(), Exam { name: "Futuro".into(), at: T + 10 * 86_400, ..Default::default() });
        bad.exams.insert("l".into(), Exam { name: "x".repeat(5000), at: T, ..Default::default() });
        let mut e = Exam { name: "Ok".into(), at: T, ..Default::default() };
        e.calls.insert("k".into(), call("domani", T));
        e.tasks.insert("t".into(), Task { day: "2027-01-10".into(), minutes: 99_999, at: T, ..Default::default() });
        bad.exams.insert("ok".into(), e);
        let mut a = Agenda::default();
        a.merge(&bad, T);
        assert_eq!(a.exams.keys().collect::<Vec<_>>(), ["ok"]);
        assert!(a.exams["ok"].calls.is_empty() && a.exams["ok"].tasks.is_empty());
    }

    #[test]
    fn unknown_kinds_do_not_lose_the_call() {
        let c: Call = serde_json::from_str(r#"{"date":"2027-01-28","kind":"laboratorio","at":3}"#).unwrap();
        assert_eq!((c.kind, c.at), (Kind::Unset, 3));
        let c: Call = serde_json::from_str(r#"{"date":"2027-01-28","kind":"oral"}"#).unwrap();
        assert_eq!(c.kind, Kind::Oral);
    }

    #[test]
    fn aim_is_the_chosen_call_then_the_next() {
        let mut a = base();
        let today = d("2027-01-11");
        assert_eq!(a.exams["x1"].aim(today).unwrap().0, "a");
        a.exams.get_mut("x1").unwrap().target = "b".into();
        assert_eq!(a.exams["x1"].aim(today).unwrap().0, "b");
        // passato quello scelto, il prossimo; senza altri, niente
        assert!(a.exams["x1"].aim(d("2027-02-21")).is_none());
        // tra gli esami, il più vicino; quelli superati no
        let mut e = Exam { name: "Statistica".into(), at: T, ..Default::default() };
        e.calls.insert("s".into(), call("2027-01-15", T));
        e.calls.insert("n".into(), call("", T));
        a.exams.insert("x2".into(), e);
        assert_eq!(a.next_call(today).unwrap().0, "x2");
        assert_eq!(a.exams["x2"].calls().last().unwrap().0, "n");
        a.exams.get_mut("x2").unwrap().passed = "2027-01-10".into();
        assert_eq!(a.next_call(today).unwrap().0, "x1");
    }

    #[test]
    fn pack_dates_keep_what_was_changed_by_hand() {
        let mut a = Agenda::default();
        let id = a.ensure_pack("chimica", "Chimica");
        assert_eq!(a.ensure_pack("chimica", "Chimica"), id);
        let p = |v: &[&str]| v.iter().map(|d| (format!("Appello {d}"), d.to_string())).collect::<Vec<_>>();
        a.pack_calls(&id, &p(&["2027-01-21", "2027-02-10", "2027-03-01"]));
        assert_eq!(a.exams[&id].calls().len(), 3);
        let e = a.exams.get_mut(&id).unwrap();
        *e.calls.get_mut("p-2027-01-21").unwrap() = call("2027-01-22", T);
        let c = e.calls.get_mut("p-2027-02-10").unwrap();
        (c.gone, c.at) = (true, T);
        // il pacchetto si aggiorna: marzo sparisce, arriva giugno
        a.pack_calls(&id, &p(&["2027-01-21", "2027-02-10", "2027-06-05"]));
        let days: Vec<_> = a.exams[&id].calls().iter().map(|(_, c)| c.date.clone()).collect();
        assert_eq!(days, ["2027-01-22", "2027-06-05"]);
    }

    #[test]
    fn linking_a_pack_uses_the_exam_already_there() {
        let mut a = base();
        a.exams.get_mut("x1").unwrap().pack = "diritto".into();
        assert_eq!(a.ensure_pack("diritto", "Diritto privato"), "x1");
        a.pack_calls("x1", &[("Gennaio".into(), "2027-01-14".into())]);
        assert_eq!(a.exams["x1"].calls().len(), 3);
    }

    #[test]
    fn written_hours() {
        let t = |s: &str| clock(s);
        assert_eq!((t("9"), t("9.30"), t(" 14:30 ")), ("09:00".into(), "09:30".into(), "14:30".into()));
        assert_eq!((t(""), t("25"), t("ore nove"), t("9:75")), Default::default());
    }

    #[test]
    fn warns_only_when_the_hours_do_not_fit() {
        let mut a = Agenda::default();
        let day = d("2027-01-15"); // venerdì
                                   // ore libere non note: nessun avviso
        assert_eq!(a.over(day, 900, None), 0);
        assert_eq!(a.over(day, 300, Some([240; 7])), 60);
        a.free = Some(Free { minutes: [60, 60, 60, 60, 240, 0, 0], at: T, auto: false });
        assert_eq!(a.over(day, 240, None), 0);
        assert_eq!(a.over(day, 254, None), 0);
        assert_eq!(a.over(day, 300, Some([600; 7])), 60);
        // «Lascia così»: torna l'avviso solo se le ore aumentano
        a.accepted.insert("2027-01-15".into(), Accepted { minutes: 300, at: T });
        assert_eq!(a.over(day, 300, None), 0);
        assert_eq!(a.over(day, 330, None), 90);
        a.prune(d("2027-01-16"), T);
        assert!(a.accepted.is_empty());
    }

    #[test]
    fn a_sheet_saves_only_what_changed() {
        let mut a = base();
        let orig = a.exams["x1"].clone();
        let mut new = orig.clone();
        new.calls.insert("a".into(), call("2027-01-30", T));
        // intanto dall'altro dispositivo: nome e un altro appello
        let e = a.exams.get_mut("x1").unwrap();
        (e.name, e.at) = ("Diritto privato".into(), T + 50);
        e.calls.insert("b".into(), call("2027-02-25", T + 50));
        a.edit("x1", &orig, &new, T + 100);
        let e = &a.exams["x1"];
        assert_eq!((e.name.as_str(), e.at), ("Diritto privato", T + 50));
        assert_eq!((e.calls["a"].date.as_str(), e.calls["a"].at), ("2027-01-30", T + 100));
        assert_eq!(e.calls["b"].date, "2027-02-25");
        // esame nuovo
        a.edit("n", &Exam::default(), &Exam { name: "Storia".into(), ..Default::default() }, T + 100);
        assert_eq!((a.exams["n"].name.as_str(), a.exams["n"].at), ("Storia", T + 100));
    }

    #[test]
    fn linking_a_pack_keeps_the_entry_written_by_hand() {
        let mut a = base();
        let p = a.ensure_pack("dir", "Diritto (pacchetto)");
        a.link("x1", "dir", T + 10);
        assert_eq!(a.by_pack("dir"), Some("x1"));
        assert_eq!(a.resolve(&p), "x1", "le ore segnate col pacchetto vanno alla voce che resta");
        assert_eq!(a.ensure_pack("dir", "Diritto (pacchetto)"), "x1", "quella del pacchetto non rinasce");
        assert_eq!(a.exams().len(), 1);
        // già collegato: niente
        a.link("x1", "altro", T + 20);
        assert_eq!(a.exams["x1"].pack, "dir");
        assert_eq!(a.resolve("sconosciuto"), "sconosciuto");
    }
}
