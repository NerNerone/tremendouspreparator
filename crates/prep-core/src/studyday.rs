//! Study day: un giorno alla settimana la squadra va in un posto vero, scelto da chi ha vinto la
//! settimana. Qui c'è solo la logica, uguale su ogni telefono e senza server:
//! - chi sceglie ([`order`]) e quale scelta vale ([`pick`]): funzioni pure dei dati ricevuti,
//!   si rifanno a ogni novità, quindi l'ordine di arrivo dei messaggi non conta;
//! - il bonus del giorno ([`Boost`]) e il recupero da solo ([`recover`]);
//! - la strada ([`Tract`]) e dove si è lungo di essa ([`Road`]): 1 punto = 1 secondo al limite.

use crate::podium::Place;
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// —— il bonus ——

/// Bonus del giorno, sommato al ritmo (le gomme, la scia, il fumo e il tetto ×5 restano com'erano).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Boost {
    #[default]
    No,
    /// study day: si parte da ×1,5; con la concentrazione da ×3,5
    Full,
    /// recuperato da solo: metà del bonus in più (×1,25 e ×2,75)
    Half,
}

impl Boost {
    /// (sempre, in più con la concentrazione). La concentrazione vale già +1,0 di suo.
    pub fn adds(self) -> (f64, f64) {
        match self {
            Boost::No => (0.0, 0.0),
            Boost::Full => (0.5, 1.0),
            Boost::Half => (0.25, 0.5),
        }
    }

    /// Il bonus di un giorno: dipende dalla data, quindi a mezzanotte cambia da sé. `today` = secondi
    /// già studiati quel giorno: il recupero vale per le prime [`RECOVER_MAX`], lo study day sempre.
    pub fn on(day: NaiveDate, sday: Option<NaiveDate>, recover_on: Option<NaiveDate>, today: u64) -> Boost {
        if sday == Some(day) {
            Boost::Full
        } else if recover_on == Some(day) && today < RECOVER_MAX {
            Boost::Half
        } else {
            Boost::No
        }
    }
}

/// Un tratto di studio diviso alle mezzanotti: ogni parte va contata col bonus del SUO giorno.
/// Serve quando il telefono ha dormito a cavallo della mezzanotte.
pub fn by_day<Tz: TimeZone>(start: i64, end: i64, tz: &Tz) -> Vec<(i64, i64, NaiveDate)> {
    let mut v = Vec::new();
    let mut a = start;
    while a < end && v.len() < 8 {
        let Some(d) = tz.timestamp_opt(a, 0).single().map(|t: DateTime<Tz>| t.date_naive()) else { break };
        let next = (0..3)
            .find_map(|h| tz.from_local_datetime(&(d + Duration::days(1)).and_hms_opt(h, 0, 0)?).earliest())
            .map(|t| t.timestamp())
            .unwrap_or(end)
            .max(a + 1);
        v.push((a, end.min(next), d));
        a = next;
    }
    v
}

// —— la scelta ——

pub const MAX_CHOICES: usize = 4;
/// «C'ero»
pub const THERE_SECS: u32 = 25 * 60;
/// oltre, quel giorno si è studiato e non si recupera più (sotto, è uno sguardo per sbaglio)
pub const RECOVER_FREE: u32 = 5 * 60;
/// il recupero dà mezzo bonus per due ore di studio: senza limite converrebbe fingere un riposo
/// di giovedì e recuperare il sabato, quando si hanno sei ore
pub const RECOVER_MAX: u64 = 2 * 3600;

/// lunedì alle 22 UTC (le 23 d'inverno): fin lì sceglie il primo, poi tocca al secondo
pub const FIRST_END: i64 = 22 * 3600;
/// martedì alle 22 UTC: poi vale una strada già fatta
pub const SECOND_END: i64 = 46 * 3600;

fn monday(w: NaiveDate) -> i64 {
    w.and_time(chrono::NaiveTime::MIN).and_utc().timestamp()
}

fn date(s: &str) -> Option<NaiveDate> {
    (s.len() == 10).then(|| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).flatten()
}

/// La scelta di chi ha vinto: giorno e tratto. Firmata con la chiave personale; ognuno la ripete
/// nel proprio stato, così resta nel gruppo anche se chi l'ha fatta spegne il telefono.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    /// lunedì della settimana in cui cade lo study day
    pub week: String,
    pub day: String,
    /// nome del posto d'arrivo
    pub place: String,
    /// impronta del file del tratto (vedi [`tract_hash`])
    pub tract: String,
    pub uid: String,
    pub at: i64,
    pub pk: String,
    pub sig: String,
}

impl Choice {
    fn digest(&self, code: &str) -> [u8; 32] {
        crate::gate::digest(
            "prep-sday-1",
            &[
                code.as_bytes(),
                self.week.as_bytes(),
                self.day.as_bytes(),
                self.place.as_bytes(),
                self.tract.as_bytes(),
                self.uid.as_bytes(),
                self.pk.as_bytes(),
                &self.at.to_be_bytes(),
            ],
        )
    }

    fn rank(&self) -> (i64, &str, &str, &str, &str) {
        (self.at, &self.day, &self.tract, &self.place, &self.sig)
    }

    pub fn sign(mut self, code: &str, sk: &str) -> Option<Choice> {
        self.pk = crate::gate::public_of(sk)?;
        self.sig = crate::gate::sign(sk, &self.digest(code))?;
        Some(self)
    }

    /// Fatta in tempo dal primo (entro lunedì sera), non nel giorno del secondo.
    fn first(&self) -> bool {
        date(&self.week).is_some_and(|w| self.at < monday(w) + FIRST_END)
    }

    /// Ben formata e firmata: un giorno di quella settimana non già passato quando si è scelto,
    /// scelta fatta entro martedì sera. I limiti di orario sono in UTC (con la tolleranza dei
    /// fusi), così ogni telefono dà la stessa risposta.
    pub fn valid(&self, code: &str) -> bool {
        let (Some(w), Some(d)) = (date(&self.week), date(&self.day)) else { return false };
        let w0 = monday(w);
        w.weekday().num_days_from_monday() == 0
            && (0..7).contains(&(d - w).num_days())
            && (w0 - 14 * 3600..w0 + SECOND_END).contains(&self.at)
            && DateTime::from_timestamp(self.at - 14 * 3600, 0).is_some_and(|t| d >= t.date_naive())
            && (1..=40).contains(&self.place.chars().count())
            && !self.place.chars().any(char::is_control)
            && self.tract.len() == 16
            && self.tract.bytes().all(|b| b.is_ascii_hexdigit())
            && !self.uid.is_empty()
            && self.uid.len() <= 64
            && crate::gate::verify(&self.pk, &self.digest(code), &self.sig)
    }
}

// —— chi c'è ——

pub const MAX_RISPOSTE: usize = 2;
/// `Sday.v` di questa versione: 1 = legge uno study day in un giorno qualsiasi
pub const VERSIONE: u8 = 1;
/// il proprio nome fra le [`Persona`]
pub const TU: &str = "tu";

/// «Quando ci sei?»: la risposta di una persona per lo study day di una settimana.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Risposta {
    /// lunedì della settimana
    pub week: String,
    /// quando è stata data: fra due della stessa settimana vale l'ultima
    pub at: i64,
    /// i giorni della settimana in cui non si può; il motivo non viaggia
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no: Vec<String>,
}

impl Risposta {
    /// Ripulisce una risposta ricevuta; `false` se è da buttare. Si risponde dal venerdì prima
    /// alla settimana stessa: un'ora fuori di lì è un dato rotto.
    fn sana(&mut self) -> bool {
        let Some(w) = date(&self.week).filter(|w| w.weekday().num_days_from_monday() == 0) else { return false };
        let no = std::mem::take(&mut self.no);
        self.no = giorni(w).iter().map(|d| chiave(*d)).filter(|d| no.contains(d)).collect();
        // un giorno di margine: il venerdì di qui comincia quando in UTC è ancora giovedì
        (monday(w) - 5 * 86400..monday(w) + 7 * 86400).contains(&self.at)
    }
}

fn chiave(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn lunedi(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday().into())
}

/// I sette giorni della settimana che comincia il lunedì `week`.
pub fn giorni(week: NaiveDate) -> [NaiveDate; 7] {
    [0, 1, 2, 3, 4, 5, 6].map(|i| week + Duration::days(i))
}

/// Le versioni di prima accettano solo scelte da giovedì a sabato, e delle altre non sanno niente:
/// rifarebbero la riserva del giovedì, con due study day nello stesso gruppo. `v` = lo stato di
/// ogni dispositivo degli altri visto di recente.
pub fn tutti_nuovi<'a>(v: impl IntoIterator<Item = Option<&'a Sday>>) -> bool {
    v.into_iter().all(|s| s.is_some_and(|s| s.v >= VERSIONE))
}

/// Fra quali giorni (0 = lunedì, compresi) si sceglie: da `oggi` a domenica, o solo da giovedì a
/// sabato finché qualcuno ha l'app di prima.
pub fn scelta_fra(oggi: usize, nuovi: bool) -> (usize, usize) {
    if nuovi {
        (oggi, 6)
    } else {
        (oggi.max(3), 5)
    }
}

/// Il giorno da proporre a chi sceglie: fra quelli di [`scelta_fra`] quello in cui possono di più;
/// a pari, il primo da giovedì in poi, se no il primo.
pub fn migliore(possono: [usize; 7], (da, a): (usize, usize)) -> usize {
    (da.min(a)..=a).max_by_key(|&i| (possono[i], i >= 3, std::cmp::Reverse(i))).unwrap_or(a)
}

/// Di quale settimana si chiede chi c'è (il suo lunedì): da venerdì della prossima; lunedì e
/// martedì di questa, finché il giorno non è scelto; mercoledì e giovedì di nessuna.
pub fn settimana_chiesta(today: NaiveDate, scelto: bool) -> Option<NaiveDate> {
    match today.weekday().num_days_from_monday() {
        0 | 1 if !scelto => Some(lunedi(today)),
        4..=6 => Some(lunedi(today) + Duration::days(7)),
        _ => None,
    }
}

/// Aggiunge `r`: di ogni settimana resta la più recente, e solo le ultime [`MAX_RISPOSTE`]
/// settimane. `true` se ora c'è `r` e prima no.
fn raccogli(v: &mut Vec<Risposta>, r: &Risposta) -> bool {
    match v.iter_mut().find(|o| o.week == r.week) {
        Some(o) if (r.at, &r.no) <= (o.at, &o.no) => return false,
        Some(o) => *o = r.clone(),
        None => v.push(r.clone()),
    }
    v.sort_by(|a, b| a.week.cmp(&b.week));
    v.drain(..v.len().saturating_sub(MAX_RISPOSTE));
    v.contains(r)
}

/// Le risposte arrivate (date qui, o da un altro proprio dispositivo) nella memoria di questo, coi
/// «non posso» `off` (giorno → sì/no, quando). Un no già segnato tiene la sua ora, che serve a
/// [`recover`]; un sì detto apposta cancella anche un no messo da solo. Dei giorni già passati
/// quando è stata data non cambia quello che c'era.
pub fn adotta(
    mie: &mut Vec<Risposta>,
    arrivate: &[Risposta],
    off: &mut BTreeMap<String, (bool, i64)>,
    now: i64,
    giorno: impl Fn(i64) -> Option<NaiveDate>,
) {
    for r in arrivate.iter().filter(|r| r.at <= now + 300) {
        let Some(w) = date(&r.week) else { continue };
        if !raccogli(mie, r) {
            continue;
        }
        let dal = giorno(r.at);
        for g in giorni(w) {
            let d = chiave(g);
            let no = r.no.contains(&d);
            if off.get(&d).is_none_or(|o| o.0 != no && Some(g) >= dal) {
                off.insert(d, (no, r.at));
            }
        }
    }
}

/// Uno della squadra, per sapere chi c'è. `attivo` = si è visto studiare nelle ultime due settimane.
#[derive(Debug, Clone, Default)]
pub struct Persona {
    pub nome: String,
    pub attivo: bool,
    pub sday: Sday,
}

/// Chi c'è un certo giorno: i nomi di chi ha risposto sì, no, e di chi non ha risposto.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Presenze {
    pub si: Vec<String>,
    pub no: Vec<String>,
    pub boh: Vec<String>,
    /// quanti possono (chi non ha risposto: secondo `off`)
    pub possono: usize,
}

impl Presenze {
    /// Contano gli attivi e chi ha risposto, nell'ordine di `v`.
    pub fn di(v: &[Persona], d: NaiveDate, now: i64) -> Presenze {
        let mut out = Presenze::default();
        for p in v {
            let r = p.sday.risposta(lunedi(d), now);
            if !p.attivo && r.is_none() {
                continue;
            }
            out.possono += usize::from(!p.sday.non_puo(d, now));
            let dove = match r {
                Some(r) if r.no.contains(&chiave(d)) => &mut out.no,
                Some(_) => &mut out.si,
                None => &mut out.boh,
            };
            dove.push(p.nome.clone());
        }
        out
    }

    pub fn totale(&self) -> usize {
        self.si.len() + self.no.len() + self.boh.len()
    }

    /// Il riquadro di chi sceglie: una riga per i sì, i no e chi non ha risposto.
    pub fn righe(&self) -> String {
        let riga = |v: &[String], uno: &str, tanti: &str| {
            (!v.is_empty()).then(|| format!("{}: {}", if v.len() == 1 { uno } else { tanti }, v.join(", ")))
        };
        [
            riga(&self.si, "C’è", "Ci sono"),
            riga(&self.no, "Non può", "Non possono"),
            riga(&self.boh, "Non ha ancora risposto", "Non hanno ancora risposto"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
    }

    /// La riga sotto un giorno in «Quando ci sei?»: gli altri che hanno risposto.
    pub fn breve(&self) -> String {
        let riga = |v: &[String], uno: &str, tanti: &str| {
            let v: Vec<&str> = v.iter().map(String::as_str).filter(|n| *n != TU).collect();
            (!v.is_empty()).then(|| format!("{} {}", if v.len() == 1 { uno } else { tanti }, elenco(&v)))
        };
        let v = [riga(&self.si, "c’è", "ci sono"), riga(&self.no, "non può", "non possono")];
        let s = v.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let mut c = s.chars();
        c.next().map_or("Nessuna risposta ancora".into(), |a| a.to_uppercase().chain(c).collect())
    }
}

/// «Anna, Bea e Carlo».
fn elenco(v: &[&str]) -> String {
    match v.split_last() {
        None => String::new(),
        Some((u, [])) => u.to_string(),
        Some((u, prima)) => format!("{} e {u}", prima.join(", ")),
    }
}

/// «Ci sei tranne venerdì»: la propria risposta in poche parole, contando i giorni da `dal`.
pub fn ci_sei(week: NaiveDate, no: &[String], dal: NaiveDate) -> String {
    const LUNGHI: [&str; 7] = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"];
    const CORTI: [&str; 7] = ["lun", "mar", "mer", "gio", "ven", "sab", "dom"];
    let resta = giorni(week).into_iter().enumerate().filter(|(_, d)| *d >= dal);
    let (no, si): (Vec<_>, Vec<_>) = resta.partition(|(_, d)| no.contains(&chiave(*d)));
    match (si.as_slice(), no.as_slice()) {
        ([], _) => "Questa volta non ci sei".into(),
        ([(i, _)], _) => format!("Ci sei {}", LUNGHI[*i]),
        (_, []) => "Ci sei tutti i giorni".into(),
        (_, [(i, _)]) => format!("Ci sei tranne {}", LUNGHI[*i]),
        _ => format!("Ci sei {}", elenco(&si.iter().map(|(i, _)| CORTI[*i]).collect::<Vec<_>>())),
    }
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

/// Quello che viaggia nello stato (`Status.sday`, facoltativo: le versioni vecchie lo saltano).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sday {
    /// che cosa sa leggere chi manda ([`VERSIONE`]); le versioni di prima non ce l'hanno
    #[serde(default, skip_serializing_if = "is_zero")]
    pub v: u8,
    /// le ultime scelte conosciute, anche degli altri
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    /// giorni, da oggi, in cui non si può (riposo o esame: il motivo non viaggia)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    /// study day fatto: punti ogni 15 minuti DI STUDIO (non l'ora del giorno), per i fantasmi
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trace: Vec<u32>,
    /// il giorno di `trace`
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub trace_day: String,
    /// «quando ci sei?», al più [`MAX_RISPOSTE`] settimane; vince su `off`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub risposte: Vec<Risposta>,
}

impl Sday {
    /// Ricevuto dagli altri: misure massime (le firme si guardano in [`Book::add`]).
    pub fn sanitize(&mut self) {
        self.choices.truncate(2 * MAX_CHOICES);
        self.off.retain(|d| date(d).is_some());
        self.off.truncate(14);
        self.trace.truncate(40);
        if date(&self.trace_day).is_none() {
            self.trace.clear();
            self.trace_day.clear();
        }
        let v = std::mem::take(&mut self.risposte);
        for mut r in v.into_iter().take(4 * MAX_RISPOSTE) {
            if r.sana() {
                raccogli(&mut self.risposte, &r);
            }
        }
    }

    /// La risposta per la settimana che comincia il lunedì `week` (mai una datata nel futuro).
    pub fn risposta(&self, week: NaiveDate, now: i64) -> Option<&Risposta> {
        let k = chiave(week);
        self.risposte.iter().find(|r| r.week == k && r.at <= now + 300)
    }

    /// Non può quel giorno? Vale la risposta; senza, `off`.
    pub fn non_puo(&self, d: NaiveDate, now: i64) -> bool {
        let k = chiave(d);
        self.risposta(lunedi(d), now).map_or(&self.off, |r| &r.no).contains(&k)
    }

    /// Più dispositivi della stessa persona: scelte e giorni si uniscono; della giornata vale la
    /// traccia più recente, poi quella con più punti; di ogni settimana la risposta più recente,
    /// che corregge anche i giorni (un no vecchio di un altro dispositivo non resta).
    pub fn merge<'a>(own: impl Iterator<Item = &'a Sday>) -> Option<Box<Sday>> {
        let mut out: Option<Box<Sday>> = None;
        for s in own {
            let o = out.get_or_insert_default();
            for c in &s.choices {
                if !o.choices.contains(c) {
                    o.choices.push(c.clone());
                }
            }
            for d in &s.off {
                if !o.off.contains(d) {
                    o.off.push(d.clone());
                }
            }
            if (&s.trace_day, s.trace.last()) > (&o.trace_day, o.trace.last()) {
                o.trace_day = s.trace_day.clone();
                o.trace = s.trace.clone();
            }
            for r in &s.risposte {
                raccogli(&mut o.risposte, r);
            }
        }
        if let Some(o) = &mut out {
            for r in &o.risposte {
                let Some(w) = date(&r.week) else { continue };
                let g = giorni(w).map(chiave);
                o.off.retain(|d| !g.contains(d));
                o.off.extend(r.no.iter().cloned());
            }
            // in ordine: le versioni vecchie ne tengono 7, i più vicini
            o.off.sort();
            o.off.dedup();
        }
        out
    }
}

/// Le scelte conosciute dal gruppo e le chiavi personali di ognuno. Una persona può averne più
/// d'una: due suoi dispositivi entrati prima di sincronizzarsi si fanno ognuno la propria.
/// Scelte e chiavi si raccolgono e basta; che cosa vale lo dice [`Book::good`], quindi non conta
/// se arriva prima la scelta o la chiave.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Book {
    #[serde(default)]
    pub choices: Vec<Choice>,
    /// chiave → utente
    #[serde(default)]
    pub keys: BTreeMap<String, String>,
}

const MAX_KEYS_EACH: usize = 8;
const MAX_BOOK: usize = 64;

impl Book {
    /// Chiave personale di un membro (`Status.gpk`). `sure` = lo dice l'amministratore, e vince.
    pub fn key(&mut self, uid: &str, pk: &str, sure: bool) {
        if uid.is_empty() || uid.len() > 64 || pk.len() != 64 {
            return;
        }
        let mine = self.keys.values().filter(|u| *u == uid).count();
        if sure || (!self.keys.contains_key(pk) && mine < MAX_KEYS_EACH) {
            self.keys.insert(pk.into(), uid.into());
        }
    }

    /// Aggiunge una scelta ricevuta (da chiunque la ripeta). `true` se è nuova.
    pub fn add(&mut self, code: &str, c: &Choice, now: i64) -> bool {
        if self.choices.contains(c) || c.at > now + 300 || !c.valid(code) {
            return false;
        }
        // di ogni chiave, per settimana, resta la più recente
        if let Some(o) = self.choices.iter_mut().find(|o| o.pk == c.pk && o.uid == c.uid && o.week == c.week) {
            if c.rank() <= o.rank() {
                return false;
            }
            *o = c.clone();
        } else {
            // pota prima le settimane vecchie, così a MAX_BOOK pieno la settimana nuova entra
            let mut weeks: BTreeSet<String> = self.choices.iter().map(|x| x.week.clone()).collect();
            weeks.insert(c.week.clone());
            while weeks.len() > MAX_CHOICES {
                weeks.pop_first();
            }
            self.choices.retain(|x| weeks.contains(&x.week));
            if !weeks.contains(&c.week) {
                return false;
            }
            if self.choices.len() >= MAX_BOOK {
                let oldest_week = self.choices.iter().map(|x| x.week.as_str()).min().map(str::to_string);
                if let Some(ow) = oldest_week.filter(|ow| ow.as_str() < c.week.as_str()) {
                    self.choices.retain(|x| x.week != ow);
                }
            }
            if self.choices.len() < MAX_BOOK {
                self.choices.push(c.clone());
            } else {
                return false;
            }
        }
        // tante settimane quante ne servono per «una delle ultime due volte», più quella nuova
        let mut weeks: BTreeSet<String> = self.choices.iter().map(|c| c.week.clone()).collect();
        while weeks.len() > MAX_CHOICES {
            weeks.pop_first();
        }
        self.choices.retain(|c| weeks.contains(&c.week));
        self.choices.sort_by(|a, b| (&a.week, &a.uid, &a.pk).cmp(&(&b.week, &b.uid, &b.pk)));
        true
    }

    /// Le scelte che valgono: firmate con una chiave di quella persona; per ognuno e settimana la
    /// più recente. Sono anche quelle da ripetere agli altri.
    pub fn good(&self) -> Vec<Choice> {
        let mut m: BTreeMap<(&str, &str), &Choice> = BTreeMap::new();
        for c in self.choices.iter().filter(|c| self.keys.get(&c.pk) == Some(&c.uid)) {
            let o = m.entry((&c.week, &c.uid)).or_insert(c);
            if c.rank() > o.rank() {
                *o = c;
            }
        }
        m.into_values().cloned().collect()
    }
}

/// Un posto nella classifica della settimana chiusa. L'ultimo criterio è l'utente, non il nome:
/// il nome può cambiare, e due telefoni darebbero vincitori diversi.
#[derive(Debug, Clone, PartialEq)]
pub struct Racer {
    pub uid: String,
    pub pts: i64,
    pub secs: u64,
}

pub fn race(v: &[Place]) -> Vec<Racer> {
    v.iter().map(|p| Racer { uid: p.id.into(), pts: p.pts.round() as i64, secs: p.secs }).collect()
}

/// Chi può scegliere, dal primo: la classifica della settimana prima, meno chi ha scelto in una
/// delle ultime due volte (in pochi: una sola, o nessuna, così resta sempre qualcuno).
/// `past` = chi ha scelto le volte prima, dalla più vecchia. Da soli non c'è study day.
pub fn order(race: &[Racer], past: &[String]) -> Vec<String> {
    let mut v: Vec<&Racer> = race.iter().filter(|r| r.secs > 0).collect();
    if v.len() < 2 {
        return vec![];
    }
    v.sort_by(|a, b| b.pts.cmp(&a.pts).then(b.secs.cmp(&a.secs)).then(a.uid.cmp(&b.uid)));
    let out: Vec<&String> = past.iter().rev().take(2.min(v.len() - 1)).collect();
    v.iter().map(|r| r.uid.clone()).filter(|u| !out.contains(&u)).collect()
}

/// A chi tocca scegliere adesso: lunedì al primo, martedì al secondo, poi a nessuno.
pub fn turn<'a>(week: &str, order: &'a [String], now: i64) -> Option<&'a String> {
    let w = monday(date(week)?);
    match now - w {
        ..FIRST_END => order.first(),
        FIRST_END..SECOND_END => order.get(1),
        _ => None,
    }
}

/// La scelta che vale per la settimana `week`: prima quelle fatte entro lunedì sera, poi quelle di
/// martedì; tra queste, quella di chi sta più in alto in [`order`]. L'app la offre solo a chi tocca
/// ([`turn`]); se poi arrivano ore in ritardo e il primo cambia, quella già fatta resta buona
/// finché non sceglie il nuovo primo.
pub fn pick<'a>(week: &str, choices: &'a [Choice], order: &[String]) -> Option<&'a Choice> {
    choices
        .iter()
        .filter(|c| c.week == week)
        .filter_map(|c| Some(((!c.first(), order.iter().position(|u| *u == c.uid)?), c)))
        .min_by_key(|(i, _)| *i)
        .map(|(_, c)| c)
}

/// Chi ha scelto le volte prima di `week`, dalla più vecchia. `race_of(lunedì)` = classifica della
/// settimana prima di quel lunedì. Le settimane senza scelta non sono «volte».
pub fn past<'a>(week: &str, choices: &'a [Choice], race_of: impl Fn(&str) -> Vec<Racer>) -> Vec<&'a Choice> {
    let weeks: BTreeSet<&str> = choices.iter().map(|c| c.week.as_str()).filter(|w| *w < week).collect();
    let mut v: Vec<&Choice> = vec![];
    for w in weeks {
        if let Some(c) = pick(w, choices, &order(&race_of(w), &chosen(&v))) {
            v.push(c);
        }
    }
    v
}

/// Chi le ha fatte, per [`order`].
pub fn chosen(past: &[&Choice]) -> Vec<String> {
    past.iter().map(|c| c.uid.clone()).collect()
}

/// Che cosa c'è questa settimana.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub week: String,
    pub day: String,
    pub place: String,
    pub tract: String,
    /// chi ha scelto; vuoto = nessuno, si rifà una strada già fatta
    pub by: String,
}

/// Il programma della settimana `week` visto a `now`. Se non sceglie né il primo né il secondo:
/// giovedì, su una strada che la squadra ha già fatto (`past`, uguale per tutti). `None` = ancora
/// da scegliere, o niente da rifare, o gruppo troppo piccolo.
pub fn plan(code: &str, week: &str, choices: &[Choice], order: &[String], past: &[&Choice], now: i64) -> Option<Plan> {
    if order.is_empty() {
        return None;
    }
    let w = date(week)?;
    if let Some(c) = pick(week, choices, order) {
        let (day, place, tract, by) = (c.day.clone(), c.place.clone(), c.tract.clone(), c.uid.clone());
        return Some(Plan { week: week.into(), day, place, tract, by });
    }
    let mut done: Vec<(&str, &str)> = past.iter().map(|c| (c.tract.as_str(), c.place.as_str())).collect();
    done.sort_unstable();
    done.dedup_by_key(|r| r.0);
    if now < monday(w) + SECOND_END || done.is_empty() {
        return None;
    }
    let h = crate::gate::digest("prep-sday-riserva", &[code.as_bytes(), week.as_bytes()]);
    let (tract, place) = done[u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize % done.len()];
    Some(Plan {
        week: week.into(),
        day: (w + Duration::days(3)).format("%Y-%m-%d").to_string(),
        place: place.into(),
        tract: tract.into(),
        by: String::new(),
    })
}

/// Il primo partito resta. Se chi ha vinto ha scelto senza rete e il secondo dopo, e qualcun altro
/// lo study day del secondo l'ha già fatto, quello è quello della settimana: altrimenti la squadra
/// ne avrebbe due. `vissuti` = (persona, giorno) di ogni traccia. La propria non basta: chi ha
/// scelto, da solo, non toglie il giorno a tutti gli altri.
pub fn partito(
    week: &str,
    choices: &[Choice],
    order: &[String],
    vissuti: &[(String, String)],
    today: NaiveDate,
) -> Option<Plan> {
    choices
        .iter()
        .filter(|c| c.week == week && date(&c.day).is_some_and(|d| d <= today))
        .filter(|c| vissuti.iter().any(|(uid, day)| *uid != c.uid && *day == c.day))
        // solo una scelta fatta quando toccava a chi l'ha fatta: la traccia non è firmata, e senza
        // questo chiunque in classifica potrebbe scavalcare chi ha vinto
        .filter(|c| turn(week, order, c.at) == Some(&c.uid))
        .filter_map(|c| Some(((&c.day, order.iter().position(|u| *u == c.uid)?), c)))
        .min_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, c)| Plan {
            week: c.week.clone(),
            day: c.day.clone(),
            place: c.place.clone(),
            tract: c.tract.clone(),
            by: c.uid.clone(),
        })
}

/// Il programma tenuto e non ancora cominciato lascia il posto a quello già [`partito`]. Il giorno
/// stesso è cominciato solo se su questo telefono si è già studiato (`studiato`).
pub fn cede(held: Option<Plan>, partito: Option<&Plan>, today: NaiveDate, studiato: bool) -> Option<Plan> {
    let cominciato = |h: &Plan| date(&h.day).is_some_and(|d| d < today || (d == today && studiato));
    held.filter(|h| partito.is_none_or(|p| h.week != p.week || cominciato(h)))
}

/// Il programma tenuto dal telefono. Dal momento in cui il giorno comincia non cambia più: i punti
/// di oggi non possono sparire perché arriva un messaggio in ritardo, o retrodatato.
pub fn keep(held: Option<Plan>, fresh: Option<Plan>, today: NaiveDate) -> Option<Plan> {
    match held {
        Some(h) if date(&h.day).is_some_and(|d| d <= today) && fresh.as_ref().is_none_or(|f| f.week <= h.week) => {
            Some(h)
        }
        // una scelta nuova non può mai cadere in un giorno già passato
        held => match fresh {
            Some(f) if date(&f.day).is_some_and(|d| d < today) => held.filter(|h| h.week == f.week),
            f => f,
        },
    }
}

/// Lo study day saputo solo a giorno passato (telefono spento quando è stato scelto): non è mai
/// stato un programma tenuto, ma conta lo stesso per l'arrivo e il recupero.
pub fn scoperto(past: &[&Choice], fresco: Option<&Plan>, today: NaiveDate) -> Option<Plan> {
    let prima = past.last().map(|c| Plan {
        week: c.week.clone(),
        day: c.day.clone(),
        place: c.place.clone(),
        tract: c.tract.clone(),
        by: c.uid.clone(),
    });
    // oltre i sei giorni non c'è più né arrivo né recupero
    let passato = |p: &Plan| date(&p.day).is_some_and(|d| d < today && (today - d).num_days() <= 6);
    fresco.cloned().into_iter().chain(prima).filter(passato).max_by(|a, b| a.week.cmp(&b.week))
}

// —— meta e recupero ——

/// Meta comune in secondi: il 70% di quanto studiano di solito quelli che ci sono. Il «solito» è la
/// mediana dei giorni con studio nei 14 prima del lunedì, al massimo 3 ore a testa.
/// `days` = per ognuno, i secondi di quei 14 giorni. Chi non può quel giorno non va passato.
pub fn goal(days: &[Vec<u32>]) -> u64 {
    let sum: u64 = days
        .iter()
        .map(|d| {
            let mut v: Vec<u32> = d.iter().copied().filter(|s| *s > 0).collect();
            v.sort_unstable();
            u64::from(v.get(v.len() / 2).copied().unwrap_or(0).min(3 * 3600))
        })
        .sum();
    // arrotondata ai 5 minuti, mai sotto i 25 a testa
    let g = (sum * 7 / 10).max(u64::from(THERE_SECS) * days.len() as u64);
    g.div_ceil(300) * 300
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recover {
    /// si può, fino a questo giorno compreso
    Until(NaiveDate),
    /// quel giorno si è studiato
    WasThere,
    /// riposo o esame non segnati prima che il giorno cominciasse
    NotOff,
    Done,
    TooLate,
    /// lo study day non è ancora finito
    NotYet,
}

/// Si può recuperare oggi lo study day `sday`? `off_at` = quando era stato segnato «non posso»;
/// `day0` = mezzanotte di quel giorno; `secs` = studio di quel giorno; `next` = lo study day dopo.
pub fn recover(
    today: NaiveDate,
    sday: NaiveDate,
    day0: i64,
    off_at: Option<i64>,
    secs: u32,
    used: bool,
    next: Option<NaiveDate>,
) -> Recover {
    let week_after = sday + Duration::days(6);
    let last = next.map_or(week_after, |n| (n - Duration::days(1)).min(week_after));
    if today <= sday {
        Recover::NotYet
    } else if used {
        Recover::Done
    } else if today > last {
        Recover::TooLate
    } else if !off_at.is_some_and(|t| t < day0) {
        Recover::NotOff
    } else if secs >= RECOVER_FREE {
        Recover::WasThere
    } else {
        Recover::Until(last)
    }
}

/// Punti del fantasma dopo `secs` secondi di studio di chi recupera: ogni amico rifà la sua
/// giornata senza le pause, un minuto di studio suo per ogni minuto tuo. Poi si ferma dov'era.
pub fn ghost(trace: &[u32], secs: u64) -> f64 {
    let i = (secs / 900) as usize;
    let at = |i: usize| if i == 0 { 0.0 } else { f64::from(trace[(i - 1).min(trace.len() - 1)]) };
    if trace.is_empty() {
        return 0.0;
    }
    at(i) + (at(i + 1) - at(i)) * (secs % 900) as f64 / 900.0
}

// —— la strada ——

/// Una parte del file: sta in un messaggio, come una foto.
pub const PART: usize = 28 * 1024;
/// Pesi massimi accettati: compresso (tutte le parti) e aperto.
pub const MAX_PACKED: usize = 1536 * 1024;
pub const MAX_OPEN: usize = 12 * 1024 * 1024;
const INDEX: &[u8] = b"PSDAY1 ";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub da: u32,
    pub a: u32,
    pub t: String,
    #[serde(default)]
    pub n: String,
    pub lim: u16,
}

/// Quello che serve qui del file del tratto (formato in docs/FORMATI.md); il resto lo legge chi
/// disegna, da [`unpack`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tract {
    pub v: u32,
    pub da: String,
    pub a: String,
    pub m: u32,
    pub pezzi: Vec<Piece>,
}

/// Impronta di una parte: la stessa delle foto, perché viaggia come una foto.
pub fn tract_hash(b: &[u8]) -> String {
    crate::group::photo_hash(b)
}

/// Comprime il file e lo spezza. La prima parte è l'indice: la sua impronta è quella del tratto,
/// e dentro ci sono le impronte delle altre, quindi nessuna si può cambiare per strada.
pub fn pack(json: &[u8]) -> Option<Vec<Vec<u8>>> {
    use std::io::Write;
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(json).ok()?;
    let b = e.finish().ok().filter(|b| b.len() <= MAX_PACKED && json.len() <= MAX_OPEN)?;
    let parts: Vec<Vec<u8>> = b.chunks(PART).map(<[u8]>::to_vec).collect();
    let mut i = INDEX.to_vec();
    i.extend(parts.iter().map(|p| tract_hash(p)).collect::<String>().bytes());
    Some(std::iter::once(i).chain(parts).collect())
}

/// Le impronte delle parti, dall'indice.
pub fn parts(index: &[u8]) -> Option<Vec<String>> {
    let s = std::str::from_utf8(index.strip_prefix(INDEX)?).ok()?;
    let ok = !s.is_empty()
        && s.len().is_multiple_of(16)
        && s.len() / 16 <= MAX_PACKED.div_ceil(PART)
        && s.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| s.as_bytes().chunks(16).map(|c| c.iter().map(|b| *b as char).collect()).collect())
}

/// Rimette insieme le parti (già controllate una per una con la loro impronta) e apre il file.
pub fn unpack(parts: &[Vec<u8>]) -> Option<Vec<u8>> {
    use std::io::Read;
    let packed = parts.concat();
    if packed.len() > MAX_PACKED {
        return None;
    }
    let mut b = Vec::new();
    flate2::read::DeflateDecoder::new(&packed[..]).take(MAX_OPEN as u64 + 1).read_to_end(&mut b).ok()?;
    (b.len() <= MAX_OPEN).then_some(b)
}

impl Tract {
    /// Un tratto che può venire da un altro telefono: dati non fidati, si controlla quello che
    /// farebbe male ai conti (numeri assurdi, buchi nella strada, testi lunghi).
    pub fn open(json: &[u8]) -> Option<Tract> {
        serde_json::from_slice::<Tract>(json).ok().filter(Tract::sane)
    }

    fn sane(&self) -> bool {
        self.v >= 1
            && (500..=5_000_000).contains(&self.m)
            && (1..=60_000).contains(&self.pezzi.len())
            && self.pezzi[0].da == 0
            && self.pezzi.last().is_some_and(|p| p.a == self.m)
            && self.pezzi.windows(2).all(|w| w[0].a == w[1].da)
            && self.pezzi.iter().all(|p| p.a > p.da && (5..=150).contains(&p.lim))
            && self.da.chars().count() <= 60
            && self.a.chars().count() <= 60
    }
}

/// Dove si è: metri lungo la linea, limite, quante volte si è già arrivati, se si sta tornando.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub s: f64,
    pub lim: u16,
    /// arrivi già fatti: 0 = prima andata
    pub trips: u32,
    /// verso la partenza (numero di arrivi dispari)
    pub back: bool,
}

/// La strada in secondi: un punto = un secondo di guida al limite. A ×3,5 si va a 3,5 volte il
/// limite, e la velocità scritta è quella vera della macchina sullo schermo.
#[derive(Debug, Clone, PartialEq)]
pub struct Road {
    /// (metri, secondi) alla fine di ogni pezzo, e il suo limite
    ends: Vec<(f64, f64, u16)>,
}

impl Road {
    pub fn new(p: &[Piece]) -> Road {
        let mut t = 0.0;
        Road {
            ends: p
                .iter()
                .map(|p| {
                    t += f64::from(p.a - p.da) * 3.6 / f64::from(p.lim);
                    (f64::from(p.a), t, p.lim)
                })
                .collect(),
        }
    }

    /// Secondi (= punti) per arrivare.
    pub fn secs(&self) -> f64 {
        self.ends.last().map_or(0.0, |e| e.1)
    }

    /// Dove si è con `pts` punti di oggi. Arrivati, si torna indietro e poi di nuovo avanti.
    pub fn spot(&self, pts: f64) -> Spot {
        let l = self.secs();
        if l <= 0.0 || !pts.is_finite() {
            return Spot { s: 0.0, lim: 50, trips: 0, back: false };
        }
        let pts = pts.max(0.0);
        let trips = (pts / l) as u32;
        let back = trips % 2 == 1;
        let mut t = pts - f64::from(trips) * l;
        if back {
            t = l - t;
        }
        let i = self.ends.partition_point(|e| e.1 < t).min(self.ends.len() - 1);
        let (s0, t0) = if i == 0 { (0.0, 0.0) } else { (self.ends[i - 1].0, self.ends[i - 1].1) };
        let (s1, t1, lim) = self.ends[i];
        Spot { s: s0 + (s1 - s0) * ((t - t0) / (t1 - t0).max(1e-9)).clamp(0.0, 1.0), lim, trips, back }
    }
}

/// Velocità sul tachimetro (km/h).
pub fn speed(lim: u16, mult: f64) -> u32 {
    (f64::from(lim) * mult).round() as u32
}
