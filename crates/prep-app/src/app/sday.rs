//! Study day nell'app: che cosa c'è questa settimana, il bonus del giorno, il file della strada che
//! gira fra i telefoni come le foto (a parti, ognuna col nome della sua impronta) e le scritte in
//! Squadra e in Home. Le regole sono in [`prep_core::studyday`], il disegno in [`super::strada`].

use super::sday_scelta::durata;
use super::strada::Via;
use super::*;
use crate::Festa;
use chrono::{Datelike, Weekday};
use prep_core::group::Status;
use prep_core::podium;
use prep_core::studyday::{self, Boost, Choice, Persona, Plan, Presenze, Recover, Risposta, Sday};
use prep_core::vfs;
use serde::{Deserialize, Serialize};

const FILE: &str = "studyday.json";
/// quante parti si chiedono insieme, e ogni quanto si richiede la stessa (secondi)
const INSIEME: usize = 3;
const RIPROVA: i64 = 7;

/// Quello che resta sul dispositivo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Salvato {
    /// per codice del gruppo
    gruppi: BTreeMap<String, Squadra>,
    /// «quel giorno non posso»: scelto a mano o da riposo ed esami, e quando è stato segnato
    off: BTreeMap<String, (bool, i64)>,
    /// lo study day che conta per me, uno a settimana anche stando in due gruppi (lunedì, giorno)
    mio: (String, String),
    /// recupero: study day saltato → giorno in cui lo si rifà
    recupero: BTreeMap<String, String>,
    /// i punti ogni 15 minuti di studio dello study day, e il giorno
    traccia: Vec<u32>,
    traccia_del: String,
    /// ultimo giorno di cui si è già visto l'arrivo della squadra
    visto: String,
    /// il foglio della scelta è già uscito da solo (settimana)
    offerto: String,
    /// «quando ci sei?»: le mie risposte, e il giorno in cui ho detto «più tardi»
    risposte: Vec<Risposta>,
    rimandato: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Squadra {
    book: studyday::Book,
    plan: Option<Plan>,
    /// l'ultimo study day passato: arrivo del giorno dopo e recupero
    ultimo: Option<Plan>,
}

/// Lo study day in memoria.
#[derive(Default)]
pub(super) struct Giorno {
    s: Salvato,
    letto: bool,
    /// ultimo conto
    at: i64,
    /// il programma della settimana del gruppo attivo, e quello passato
    pub(super) plan: Option<Plan>,
    ultimo: Option<Plan>,
    /// chi può scegliere, dal primo, e se adesso tocca a me
    pub(super) tocca: bool,
    /// tocca a me perché chi ha vinto ha scelto da poco o non ha scelto
    supplente: bool,
    /// di quella settimana si sta ancora scegliendo
    attesa: bool,
    recupera: Option<NaiveDate>,
    /// il tratto aperto, e l'ultimo file che non andava
    via: Option<Rc<Via>>,
    rotto: String,
    chieste: BTreeMap<String, (i64, usize)>,
    /// meta della squadra e secondi fatti insieme
    meta: (u64, u64),
    /// la squadra, per sapere chi c'è: gli altri per nome, poi io
    gente: Vec<Persona>,
    /// di questa settimana il giorno è già stato scelto (anche se intanto è passato)
    scelto: bool,
    /// tutti nel gruppo leggono uno study day in un giorno qualsiasi
    pub(super) nuovi: bool,
    /// «quando ci sei?»: la settimana del foglio, i giorni accesi (lun-dom) e quanti sono passati
    quando: Option<NaiveDate>,
    mie: [bool; 7],
    primo: usize,
    /// si è in Squadra, e fino a quando si può ancora fare la domanda
    in_squadra: bool,
    chiedi_fino: i64,
    /// prova: la settimana di cui si chiede
    forzata: Option<NaiveDate>,
    /// chi recupera rivede gli amici: nome, mezzo e punti ogni 15 minuti
    pub(super) fantasmi: Vec<(String, prep_core::group::Status, Vec<u32>)>,
    /// il foglio della scelta
    pub(super) scelta: super::sday_scelta::Scelta,
    /// prova: questo tratto oggi (modalità dimostrativa)
    demo: bool,
}

pub(super) fn data(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

pub(super) fn chiave(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub(super) fn lunedi(d: NaiveDate) -> NaiveDate {
    d - chrono::Duration::days(d.weekday().num_days_from_monday().into())
}

pub(super) fn giorno(d: NaiveDate) -> &'static str {
    match d.weekday() {
        Weekday::Mon => "lunedì",
        Weekday::Tue => "martedì",
        Weekday::Wed => "mercoledì",
        Weekday::Thu => "giovedì",
        Weekday::Fri => "venerdì",
        Weekday::Sat => "sabato",
        Weekday::Sun => "domenica",
    }
}

pub(super) fn maiuscola(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|a| a.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// «a Siena», «ad Ancona».
pub(super) fn verso(posto: &str) -> String {
    let ad = posto.chars().next().is_some_and(|c| matches!(c, 'A' | 'a' | 'À' | 'à'));
    format!("{} {posto}", if ad { "ad" } else { "a" })
}

fn parte(base: &std::path::Path, hash: &str) -> Option<std::path::PathBuf> {
    crate::photo::valid_hash(hash).then(|| base.join("strade").join(hash))
}

/// «36 km», «8,4 km».
pub(super) fn km(m: f64) -> String {
    if m < 10_000.0 {
        format!("{:.1} km", m / 1000.0).replace('.', ",")
    } else {
        format!("{} km", (m / 1000.0).round())
    }
}

impl Ctrl {
    fn sday_leggi(&mut self) {
        if !std::mem::replace(&mut self.sday.letto, true) {
            let t = vfs::read_to_string(&self.store.base.join(FILE)).unwrap_or_default();
            self.sday.s = serde_json::from_str(&t).unwrap_or_default();
        }
    }

    fn sday_salva(&mut self, prima: &Salvato) {
        if self.sday.s != *prima {
            if let Ok(t) = serde_json::to_vec(&self.sday.s) {
                let _ = vfs::write(&self.store.base.join(FILE), &t);
            }
        }
    }

    /// Segna che il foglio della scelta è uscito da solo questa settimana; `false` se era già uscito.
    pub(super) fn sday_offerto(&mut self, week: &str) -> bool {
        let prima = self.sday.s.clone();
        let nuovo = prima.offerto != week;
        self.sday.s.offerto = week.into();
        self.sday_salva(&prima);
        nuovo
    }

    /// L'interruttore in Impostazioni: spento toglie scelta e scritte, il bonus del giorno resta.
    pub(super) fn sday_accendi(&mut self, on: bool) {
        let mut s = self.store.settings();
        s.sday_off = !on;
        let _ = self.store.save_settings(&s);
        self.refresh_group();
    }

    pub(super) fn sday_acceso(&self) -> bool {
        !self.store.settings().sday_off
    }

    /// Il bonus di un giorno, con `secs` secondi già studiati quel giorno.
    pub(super) fn sday_boost(&self, d: NaiveDate, secs: u64) -> Boost {
        Boost::on(d, data(&self.sday.s.mio.1), self.sday.recupera, secs)
    }

    /// Oggi è lo study day (o il giorno in cui lo si recupera)?
    pub(super) fn sday_oggi(&self) -> Option<&Plan> {
        let oggi = Local::now().date_naive();
        if self.sday.recupera == Some(oggi) {
            return self.sday.ultimo.as_ref();
        }
        self.sday.plan.as_ref().filter(|p| data(&p.day) == Some(oggi))
    }

    /// La strada da disegnare oggi al posto del circuito, se c'è il file.
    pub(super) fn sday_via(&self) -> Option<Rc<Via>> {
        if self.sday.demo {
            return self.sday.via.clone();
        }
        let p = self.sday_oggi()?;
        self.sday.via.as_ref().filter(|v| v.hash == p.tract).cloned()
    }

    /// La strada di quel giorno, se era lo study day della squadra e il file c'è.
    pub(super) fn sday_via_di(&self, d: NaiveDate) -> Option<Rc<Via>> {
        let p = self.sday.plan.iter().chain(&self.sday.ultimo).find(|p| data(&p.day) == Some(d))?;
        self.sday.via.clone().filter(|v| v.hash == p.tract && self.sday_acceso())
    }

    pub(super) fn sday_strada(&self) -> bool {
        self.sday_via().is_some()
    }

    /// Chi si recupera corre coi fantasmi, non con gli amici di oggi.
    pub(super) fn sday_da_solo(&self) -> bool {
        self.sday.recupera == Some(Local::now().date_naive())
    }

    /// Quello che viaggia nello stato, con la mappa di calore.
    pub(super) fn sday_stato(&mut self) -> Option<Box<Sday>> {
        self.sday_leggi();
        let code = self.groups.active.clone();
        let s = &self.sday.s;
        let mut choices = s.gruppi.get(&code).map(|g| g.book.good()).unwrap_or_default();
        choices.sort_by(|a, b| b.week.cmp(&a.week).then(b.at.cmp(&a.at)));
        choices.truncate(2 * studyday::MAX_CHOICES);
        let week = chiave(lunedi(Local::now().date_naive()));
        // da oggi: le versioni vecchie ne tengono 7, i più vicini
        let oggi = chiave(Local::now().date_naive());
        // con app di prima nel gruppo contano solo giovedì-sabato: gli altri gli ruberebbero il posto
        let conta =
            |d: &str| self.sday.nuovi || data(d).is_some_and(|d| (3..=5).contains(&d.weekday().num_days_from_monday()));
        let off =
            s.off.iter().filter(|(d, v)| v.0 && **d >= oggi && conta(d)).map(|(d, _)| d.clone()).take(14).collect();
        let risposte = s.risposte.iter().filter(|r| r.week >= week).cloned().collect();
        let v = studyday::VERSIONE;
        let out = Sday { v, choices, off, trace: s.traccia.clone(), trace_day: s.traccia_del.clone(), risposte };
        // sempre, anche vuoto: dice agli altri che cosa si sa leggere
        Some(Box::new(out))
    }

    /// Le strade che la squadra può chiedere: solo parti di tratti delle scelte conosciute.
    pub(super) fn sday_parte(&self, hash: &str) -> Option<Vec<u8>> {
        let p = parte(&self.store.base, hash)?;
        let mia = |h: &str| {
            h == hash
                || parte(&self.store.base, h)
                    .and_then(|q| vfs::read(&q).ok())
                    .and_then(|i| studyday::parts(&i))
                    .is_some_and(|ps| ps.iter().any(|x| x == hash))
        };
        let tratti = self.sday.s.gruppi.values().flat_map(|g| g.book.choices.iter().map(|c| c.tract.as_str()));
        tratti.collect::<BTreeSet<_>>().into_iter().any(mia).then(|| vfs::read(&p).ok())?
    }

    /// Una parte di strada arrivata dagli altri. `true` se era attesa (e allora non è una foto).
    pub(super) fn sday_parte_in(&mut self, hash: &str, bytes: &[u8]) -> bool {
        if !self.sday.chieste.contains_key(hash) {
            return false;
        }
        if bytes.len() <= studyday::PART + 64 && studyday::tract_hash(bytes) == hash {
            let Some(p) = parte(&self.store.base, hash) else { return true };
            self.sday.chieste.remove(hash);
            let _ = vfs::create_dir_all(&self.store.base.join("strade"));
            let _ = vfs::write(&p, bytes);
            self.sday.at = 0;
            self.refresh_group();
        }
        true
    }

    /// Le parti di un tratto preparato qui.
    pub(super) fn sday_archivia(&mut self, parti: &[Vec<u8>]) -> Option<String> {
        let _ = vfs::create_dir_all(&self.store.base.join("strade"));
        for b in parti {
            let p = parte(&self.store.base, &studyday::tract_hash(b))?;
            vfs::write(&p, b).ok()?;
        }
        parti.first().map(|i| studyday::tract_hash(i))
    }

    /// Apre il tratto `hash` se c'è tutto; se manca qualcosa lo chiede a chi è collegato.
    fn sday_apri(&mut self, hash: &str, da: &str, now: i64) {
        if self.sday.via.as_ref().is_some_and(|v| v.hash == hash) || self.sday.rotto == hash {
            return;
        }
        if !crate::photo::valid_hash(hash) {
            self.sday.rotto = hash.into();
            return;
        }
        let base = self.store.base.clone();
        let leggi = |h: &str| {
            let p = parte(&base, h)?;
            vfs::read(&p).ok().filter(|b| studyday::tract_hash(b) == h)
        };
        let Some(indice) = leggi(hash) else {
            return self.sday_chiedi(&[hash.to_string()], da, now);
        };
        let Some(nomi) = studyday::parts(&indice) else {
            self.sday.rotto = hash.into();
            return;
        };
        let letti: Vec<Option<Vec<u8>>> = nomi.iter().map(|h| leggi(h)).collect();
        let manca: Vec<String> = nomi.iter().zip(&letti).filter(|(_, b)| b.is_none()).map(|(h, _)| h.clone()).collect();
        if !manca.is_empty() {
            return self.sday_chiedi(&manca, da, now);
        }
        let parti: Vec<Vec<u8>> = letti.into_iter().flatten().collect();
        match studyday::unpack(&parti).and_then(|j| Via::apri(hash, &j)) {
            Some(v) => self.sday.via = Some(Rc::new(v)),
            None => self.sday.rotto = hash.into(),
        }
    }

    /// Chiede le parti a uno alla volta, cominciando da chi ha scelto: mai a tutti insieme, che
    /// risponderebbero tutti.
    fn sday_chiedi(&mut self, manca: &[String], da: &str, now: i64) {
        if !self.group.as_ref().is_some_and(|p| p.started) {
            return;
        }
        let Some(g) = self.groups.active() else { return };
        let me = self.uid_cache.as_ref().map(|u| u.0.clone()).unwrap_or_default();
        let mut chi: Vec<(bool, String)> = g
            .members
            .iter()
            .filter(|(u, _)| **u != me)
            .flat_map(|(u, m)| m.devices.iter().map(move |(d, s)| (u, d, s)))
            .filter(|(_, _, s)| now - s.last_seen < 45 && !s.status.gpk.is_empty())
            .map(|(u, d, _)| (u != da, d.clone()))
            .collect();
        chi.sort();
        if chi.is_empty() {
            return;
        }
        let mut via = vec![];
        for h in manca {
            if via.len() >= INSIEME {
                break;
            }
            let (t, n) = self.sday.chieste.get(h).copied().unwrap_or((0, 0));
            if now - t >= RIPROVA {
                self.sday.chieste.insert(h.clone(), (now, n + 1));
                via.push((chi[n % chi.len()].1.clone(), h.clone()));
            }
        }
        for (to, hash) in via {
            let msg = prep_core::group::GroupMsg::PhotoGet { hash };
            self.with_engine(Sess::Group, move |e, _| vec![e.group_msg_to(Some(&to), msg)]);
        }
    }

    /// Rifà i conti dello study day (ogni pochi secondi, o subito con `at` a zero).
    pub(super) fn sday_conta(&mut self, now: i64) {
        self.sday_leggi();
        if self.sday.demo || (now - self.sday.at).abs() < 5 {
            return;
        }
        self.sday.at = now;
        let prima = self.sday.s.clone();
        let oggi = Local::now().date_naive();
        self.sday_traccia(oggi, now);
        let gruppo = self.groups.active().is_some_and(|g| !g.needs_key() || !g.key.is_empty());
        if gruppo {
            self.sday_squadra(oggi, now);
        } else {
            (self.sday.plan, self.sday.tocca, self.sday.attesa, self.sday.scelto) = (None, false, false, false);
            self.sday.gente.clear();
        }
        // il bonus: uno a settimana, e una volta cominciato non sparisce più
        let week = chiave(lunedi(oggi));
        if let Some(p) = self.sday.plan.as_ref().filter(|p| data(&p.day) == Some(oggi)) {
            if self.sday.s.mio.0 != week {
                let day = p.day.clone();
                self.study_flush(now);
                self.sday.s.mio = (week.clone(), day);
            }
        }
        // riposo ed esami valgono come «non posso», se sono segnati prima che il giorno cominci
        for d in (1..=7).map(|i| oggi + chrono::Duration::days(i)) {
            if !self.sday_impegno(d, oggi).is_empty() {
                self.sday.s.off.entry(chiave(d)).or_insert((true, now));
            }
        }
        let vecchio = chiave(oggi - chrono::Duration::days(30));
        self.sday.s.off.retain(|d, _| *d >= vecchio);
        self.sday.s.recupero.retain(|d, _| *d >= vecchio);
        self.sday.s.risposte.retain(|r| r.week >= week);
        // se intanto oggi è diventato study day, vale quello: niente recupero a schermo
        let festa = data(&self.sday.s.mio.1) == Some(oggi);
        self.sday.recupera = self.sday.s.recupero.values().filter_map(|d| data(d)).find(|d| *d == oggi && !festa);
        self.sday_salva(&prima);
        // la strada: quella di questa settimana, o quella da recuperare
        let serve = match self.sday_recupero() {
            Recover::Until(_) | Recover::Done if self.sday_da_solo() => self.sday.ultimo.clone(),
            _ => {
                // il giorno dopo uno study day serve ancora la sua strada, per l'arrivo: quella
                // nuova può aspettare, se non è per oggi o domani
                let ieri = self.sday.ultimo.as_ref().filter(|u| data(&u.day) == oggi.pred_opt());
                let presto = |p: &&Plan| data(&p.day).is_some_and(|d| d <= oggi + chrono::Duration::days(1));
                let nuova = self.sday.plan.as_ref().filter(|p| ieri.is_none() || presto(p));
                nuova.or(ieri).or(self.sday.ultimo.as_ref()).cloned()
            }
        };
        if let Some(p) = serve {
            self.sday_apri(&p.tract, &p.by, now);
        }
    }

    /// «Esame», «Riposo» o niente: resta su questo dispositivo.
    fn sday_impegno(&mut self, d: NaiveDate, oggi: NaiveDate) -> &'static str {
        if self.agenda.exams().iter().any(|(_, e)| e.aim(oggi).and_then(|(_, c)| c.day()) == Some(d)) {
            "Esame"
        } else if self.nudge().rests(d) {
            "Riposo"
        } else {
            ""
        }
    }

    /// Lo studio di oggi, punti compresi quelli in corso, da questo e dagli altri propri dispositivi.
    fn sday_mio(&mut self, now: i64) -> (u64, f64) {
        let ck = prep_core::group::Clock::local(now);
        let m = self.my_combined_status(now, &ck);
        (prep_core::group::live(&m, &ck).0, prep_core::group::live_pts(&m, &ck)[0])
    }

    /// La traccia per i fantasmi: i punti ogni 15 minuti di studio.
    fn sday_traccia(&mut self, oggi: NaiveDate, now: i64) {
        if data(&self.sday.s.mio.1) != Some(oggi) {
            return;
        }
        let (secs, pts) = self.sday_mio(now);
        let k = chiave(oggi);
        if self.sday.s.traccia_del != k {
            self.sday.s.traccia_del = k;
            self.sday.s.traccia.clear();
        }
        let n = ((secs / 900) as usize).min(40);
        // più quarti insieme (scelta arrivata a giornata iniziata): in proporzione, non tutti subito
        let quarti = secs as f64 / 900.0;
        while self.sday.s.traccia.len() < n {
            let v = (pts.max(0.0) * (self.sday.s.traccia.len() + 1) as f64 / quarti) as u32;
            let v = v.max(self.sday.s.traccia.last().copied().unwrap_or(0));
            self.sday.s.traccia.push(v);
        }
    }

    fn sday_squadra(&mut self, oggi: NaiveDate, now: i64) {
        let Some(people) = self.podium_people() else { return };
        let me_dev = self.device_id();
        // oggi si è già studiato? (la traccia ha il primo punto solo dopo un quarto d'ora)
        let studiato = self.sday_mio(now).0 > 0;
        if let Some(g) = self.groups.active() {
            // ogni dispositivo degli altri (anche miei) visto nelle ultime due settimane
            let visto = |t: i64| now - t < 14 * 86400;
            let altri = g.members.iter().filter(|(u, _)| !g.removed.contains(*u) && **u != me_dev);
            self.sday.nuovi = studyday::tutti_nuovi(altri.flat_map(|(u, m)| {
                let solo = (m.devices.is_empty() && *u != people.me && visto(m.last_seen)).then_some(&m.status);
                let disp = m.devices.iter().filter(|(d, s)| **d != me_dev && visto(s.last_seen));
                disp.map(|(_, s)| &s.status).chain(solo).map(|s| s.sday.as_deref())
            }));
        }
        let Some(g) = self.groups.active_mut() else { return };
        let (code, my_pk) = (g.code.clone(), g.my_pk());
        // chiavi e scelte: da ogni dispositivo che si è fatto sentire
        let mut chiavi = vec![];
        let mut scelte: Vec<Choice> = vec![];
        // chi lo study day l'ha fatto davvero, e quando (i miei dispositivi contano come me)
        let mut vissuti: Vec<(String, String)> = vec![];
        if !self.sday.s.traccia.is_empty() {
            vissuti.push((people.me.clone(), self.sday.s.traccia_del.clone()));
        }
        for (uid, m) in &g.members {
            for s in m.devices.values().map(|d| &d.status).chain(std::iter::once(&m.status)) {
                chiavi.push((uid.clone(), s.gpk.clone()));
                scelte.extend(s.sday.iter().flat_map(|d| d.choices.iter().cloned()));
                if !g.removed.contains(uid) {
                    let chi = if *uid == me_dev { &people.me } else { uid };
                    let fatti = s.sday.iter().filter(|d| !d.trace.is_empty());
                    vissuti.extend(fatti.map(|d| (chi.clone(), d.trace_day.clone())));
                }
            }
        }
        // un altro gruppo ha lo study day oggi: il bonus resta anche se qui il giorno si sposta
        let altrove = self
            .sday
            .s
            .gruppi
            .iter()
            .any(|(c, s)| *c != code && s.plan.as_ref().is_some_and(|p| data(&p.day) == Some(oggi)));
        let sq = self.sday.s.gruppi.entry(code.clone()).or_default();
        sq.book.key(&people.me, &my_pk, true);
        for (u, k) in chiavi {
            sq.book.key(&u, &k, false);
        }
        for c in &scelte {
            sq.book.add(&code, c, now);
        }
        let week = chiave(lunedi(oggi));
        let race = |w: &str| {
            let Some(w) = data(w) else { return vec![] };
            let (from, to) = (w - chrono::Duration::days(7), w - chrono::Duration::days(1));
            let v = podium::standings(people.all.iter().map(|(i, s)| (i.as_str(), s)), oggi, from, to);
            studyday::race(&podium::in_race(v))
        };
        let buone = sq.book.good();
        let past = studyday::past(&week, &buone, race);
        let gara = race(&week);
        let order = studyday::order(&gara, &studyday::chosen(&past));
        let fatto = studyday::partito(&week, &buone, &order, &vissuti, oggi);
        let fresco = fatto.clone().or_else(|| studyday::plan(&code, &week, &buone, &order, &past, now));
        if let Some(p) = sq.plan.as_ref().filter(|p| data(&p.day).is_some_and(|d| d < oggi)) {
            sq.ultimo = Some(p.clone());
        }
        let tenuto = studyday::cede(sq.plan.clone(), fatto.as_ref(), oggi, studiato);
        let di_oggi = |p: &Option<Plan>| p.as_ref().is_some_and(|p| data(&p.day) == Some(oggi));
        let aveva_oggi = tenuto.is_none() && di_oggi(&sq.plan);
        let nuovo = studyday::keep(tenuto, fresco.clone(), oggi);
        if aveva_oggi && !altrove && !di_oggi(&nuovo) && self.sday.s.mio == (week.clone(), chiave(oggi)) {
            self.sday.s.mio = Default::default();
        }
        let fresco_perso = fresco.as_ref().filter(|_| nuovo.is_none());
        if let Some(p) = studyday::scoperto(&past, fresco_perso, oggi) {
            if sq.ultimo.as_ref().is_none_or(|u| u.week < p.week) {
                sq.ultimo = Some(p);
            }
        }
        // la scelta è cambiata dopo averla già vista: lo si dice
        let cambio = match (&sq.plan, &nuovo) {
            (Some(a), Some(b)) if a.week == b.week && a.tract != b.tract => Some(b.clone()),
            _ => None,
        };
        sq.plan = nuovo.clone();
        let tocca = studyday::turn(&week, &order, now).is_some_and(|u| *u == people.me);
        let mia = buone.iter().any(|c| c.week == week && c.uid == people.me);
        // scelta anche se il giorno è passato e il programma non si è tenuto: non si rifà
        let scelta = fresco.iter().chain(&nuovo).any(|p| p.week == week);
        self.sday.scelto = scelta;
        self.sday.supplente = gara.first().is_some_and(|r| r.uid != people.me);
        self.sday.tocca = tocca && !mia && !scelta;
        self.sday.attesa = !order.is_empty() && !scelta && studyday::turn(&week, &order, now).is_some();
        self.sday.plan = nuovo.filter(|p| p.week == week);
        self.sday.ultimo = sq.ultimo.clone();
        // le risposte date da un altro mio dispositivo valgono anche qui
        if let Some(d) = people.all.iter().find(|(id, _)| *id == people.me).and_then(|(_, s)| s.sday.as_deref()) {
            studyday::adotta(&mut self.sday.s.risposte, &d.risposte, &mut self.sday.s.off, now, giorno_di);
        }
        // chi c'è: conta chi si è fatto vedere nelle ultime due settimane, e chi ha risposto
        let mio = &self.sday.s;
        let persone: Vec<(Persona, &Status)> = people
            .all
            .iter()
            .map(|(id, s)| {
                let io = *id == people.me;
                let mut sday = s.sday.as_deref().cloned().unwrap_or_default();
                if io {
                    sday.risposte.clone_from(&mio.risposte);
                    sday.off.extend(mio.off.iter().filter(|(_, v)| v.0).map(|(d, _)| d.clone()));
                }
                let attivo = io || s.hist.as_ref().is_some_and(|h| h.on(oggi).iter().take(14).any(|x| *x > 0));
                let nome = if io { studyday::TU.into() } else { s.name.clone() };
                (Persona { nome, attivo, sday }, s)
            })
            .collect();
        // la meta comune: solo chi quel giorno può
        let ck = prep_core::group::Clock::local(now);
        if let Some(d) = self.sday.plan.as_ref().and_then(|p| data(&p.day)) {
            let passati = (oggi - lunedi(oggi)).num_days().max(0) as usize;
            let giorni: Vec<Vec<u32>> = persone
                .iter()
                .filter(|(q, _)| q.attivo || q.sday.risposta(lunedi(d), now).is_some())
                .filter(|(q, _)| !q.sday.non_puo(d, now))
                .filter_map(|(_, s)| Some(s.hist.as_ref()?.on(oggi).into_iter().skip(passati + 1).take(14).collect()))
                .collect();
            let fatti = people.all.iter().map(|(_, s)| prep_core::group::live(s, &ck).0).sum();
            self.sday.meta = (if giorni.is_empty() { 0 } else { studyday::goal(&giorni) }, fatti);
        }
        self.sday.gente = persone.into_iter().map(|p| p.0).collect();
        self.sday.gente.sort_by_cached_key(|p| (p.nome == studyday::TU, p.nome.to_lowercase()));
        let ultimo = self.sday.ultimo.as_ref().map(|p| p.day.clone()).unwrap_or_default();
        self.sday.fantasmi = people
            .all
            .iter()
            .filter(|(id, _)| *id != people.me)
            .filter_map(|(id, s)| {
                let t = s.sday.as_ref().filter(|x| x.trace_day == ultimo && !x.trace.is_empty())?;
                Some((id.clone(), s.clone(), t.trace.clone()))
            })
            .collect();
        if let Some(p) = cambio {
            if let Some(d) = data(&p.day) {
                self.toast(format!("Cambio: {} si va {}", giorno(d), verso(&p.place)));
            }
        }
    }

    /// Si può recuperare l'ultimo study day?
    pub(super) fn sday_recupero(&self) -> Recover {
        let oggi = Local::now().date_naive();
        let Some(u) = &self.sday.ultimo else { return Recover::NotYet };
        let Some(d) = data(&u.day) else { return Recover::NotYet };
        let day0 = Local
            .from_local_datetime(&d.and_time(chrono::NaiveTime::MIN))
            .earliest()
            .map_or(i64::MAX, |t| t.timestamp());
        let off = self.sday.s.off.get(&u.day).filter(|v| v.0).map(|v| v.1);
        let secs = self.study_log.combined().day(d) as u32;
        let usato = self.sday.s.recupero.get(&u.day).is_some_and(|x| data(x) != Some(oggi));
        let next = self.sday.plan.as_ref().and_then(|p| data(&p.day)).filter(|n| *n > d);
        studyday::recover(oggi, d, day0, off, secs, usato, next)
    }

    /// «Oggi»: prima si dice che vale una volta sola.
    pub(super) fn sday_chiedi_recupero(&mut self) {
        self.open_dialog(
            Dialog::SdayRecover,
            "Recuperi oggi?",
            "Vale una volta, solo oggi: due ore di bonus dal primo minuto di studio.",
            "Recupera",
        );
    }

    /// «Oggi»: si recupera adesso, una volta sola.
    pub(super) fn sday_recupera(&mut self) {
        let now = Self::now_secs();
        let Some(d) = self.sday.ultimo.as_ref().map(|p| p.day.clone()) else { return };
        if !matches!(self.sday_recupero(), Recover::Until(_)) {
            return;
        }
        // il tratto in corso si chiude col moltiplicatore di prima
        self.study_flush(now);
        let prima = self.sday.s.clone();
        self.sday.s.recupero.insert(d, chiave(Local::now().date_naive()));
        self.sday_salva(&prima);
        self.sday.at = 0;
        self.sday.via = None;
        self.refresh_group();
    }

    /// «Quel giorno non posso».
    pub(super) fn sday_non_posso(&mut self, on: bool) {
        let Some(d) = self.sday.plan.as_ref().and_then(|p| data(&p.day)) else { return };
        let week = lunedi(d);
        let off = &self.sday.s.off;
        let no = studyday::giorni(week)
            .into_iter()
            .filter(|g| if *g == d { on } else { off.get(&chiave(*g)).is_some_and(|v| v.0) })
            .map(chiave)
            .collect();
        self.sday_risposta(week, no);
    }

    /// La mia risposta di quella settimana: si tiene e parte agli altri.
    fn sday_risposta(&mut self, week: NaiveDate, no: Vec<String>) {
        let now = Self::now_secs();
        let prima = self.sday.s.clone();
        let at = self.sday_mia(week).map_or(now, |r| now.max(r.at + 1));
        let r = Risposta { week: chiave(week), at, no };
        studyday::adotta(&mut self.sday.s.risposte, &[r], &mut self.sday.s.off, at, giorno_di);
        self.sday_salva(&prima);
        self.sday.at = 0;
        self.hist_sent = 0;
        self.card_stored.0 = 0;
        self.group_send();
        self.refresh_group();
    }

    fn sday_mia(&self, week: NaiveDate) -> Option<&Risposta> {
        let k = chiave(week);
        self.sday.s.risposte.iter().find(|r| r.week == k)
    }

    /// La settimana di cui si può dire chi c'è, adesso (serve una squadra di almeno due).
    fn sday_domanda(&self, oggi: NaiveDate) -> Option<NaiveDate> {
        if !self.sday_acceso() || self.sday.gente.len() < 2 {
            return None;
        }
        self.sday.forzata.or_else(|| studyday::settimana_chiesta(oggi, self.sday.scelto))
    }

    /// Niente altro in vista: la domanda può uscire.
    fn sday_libero(&self) -> bool {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let coperto = st.get_sday_open()
            || st.get_grp_pit_open()
            || st.get_grp_cal_open()
            || st.get_news_visible()
            || st.get_legal_visible()
            || st.get_update_required()
            || st.get_pod_visible()
            || st.get_day_visible()
            || ui.global::<Festa>().get_gp_visible()
            || st.get_sheet_open()
            || st.get_inv_open()
            || st.get_fs_open()
            || st.get_vf_open()
            || st.get_gd_open()
            || st.get_crop_visible()
            || st.get_offer_branch()
            || st.get_profile_open()
            || st.get_focus_open()
            || st.get_focus_active()
            || st.get_px_full()
            || st.get_side_menu() >= 0;
        // `intro_done`: podio, note legali e novità dell'apertura sono già passati
        !coperto && self.dialog.is_none() && self.intro_done && self.podium_cur.is_none()
    }

    /// Il foglio «Quando ci sei?»: i giorni non passati, accesi tutti tranne riposo ed esami (o
    /// quelli già detti).
    pub(super) fn sday_apri_presenze(&mut self) {
        let oggi = Local::now().date_naive();
        let Some(week) = self.sday_domanda(oggi) else { return };
        let g = studyday::giorni(week);
        let primo = g.iter().filter(|d| **d < oggi).count();
        let impegni = g.map(|d| self.sday_impegno(d, oggi));
        let mie = match self.sday_mia(week) {
            Some(r) => g.map(|d| !r.no.contains(&chiave(d))),
            None => std::array::from_fn(|i| {
                impegni[i].is_empty() && !self.sday.s.off.get(&chiave(g[i])).is_some_and(|v| v.0)
            }),
        };
        (self.sday.quando, self.sday.mie, self.sday.primo) = (Some(week), mie, primo);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let now = Self::now_secs();
        let quale = if week > lunedi(oggi) { "della settimana prossima" } else { "di questa settimana" };
        let nome = |d: &NaiveDate| ss(format!("{} {}", maiuscola(giorno(*d)), d.day()));
        let chi = |d: &NaiveDate| ss(Presenze::di(&self.sday.gente, *d, now).breve());
        st.set_sday_msg(ss(format!("Study day {quale}")));
        st.set_sday_giorni(model(g[primo..].iter().map(nome).collect()));
        st.set_sday_elenco(model(g[primo..].iter().map(chi).collect()));
        st.set_sday_note(model(impegni[primo..].iter().map(|s| ss(*s)).collect()));
        st.set_sday_mie(model(mie[primo..].to_vec()));
        st.set_sday_step(4);
        st.set_sday_open(true);
    }

    pub(super) fn sday_tocca(&mut self, i: i32) {
        let primo = self.sday.primo;
        if let Some(v) = usize::try_from(i).ok().and_then(|i| self.sday.mie.get_mut(primo + i)) {
            *v = !*v;
        }
        self.ui().global::<AppState>().set_sday_mie(model(self.sday.mie[primo..].to_vec()));
    }

    /// «Conferma». Dei giorni passati resta quello che c'era.
    pub(super) fn sday_rispondi(&mut self) {
        let Some(week) = self.sday.quando else { return };
        let oggi = Local::now().date_naive();
        let no = studyday::giorni(week)
            .into_iter()
            .zip(self.sday.mie)
            .filter(|(d, si)| if *d < oggi { self.sday.s.off.get(&chiave(*d)).is_some_and(|v| v.0) } else { !si })
            .map(|(d, _)| chiave(d))
            .collect();
        self.sday_risposta(week, no);
        self.sday_chiudi();
        self.toast("Ora lo sa la squadra");
    }

    /// Foglio chiuso senza rispondere: per oggi non si richiede (il martedì è l'ultimo giorno,
    /// domani la domanda non c'è più).
    pub(super) fn sday_rimanda(&mut self) {
        let Some(week) = self.sday.quando.take() else { return };
        if self.sday_mia(week).is_some() {
            return;
        }
        let prima = self.sday.s.clone();
        self.sday.s.rimandato = chiave(Local::now().date_naive());
        self.sday_salva(&prima);
        let domani = Local::now().date_naive() + chrono::Duration::days(1);
        self.toast(if studyday::settimana_chiesta(domani, self.sday.scelto) == Some(week) {
            "Te lo richiedo domani"
        } else {
            "Puoi rispondere oggi da Squadra"
        });
    }

    /// La riga in Squadra, e la domanda quando ci si entra.
    fn sday_chi(&mut self, now: i64) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let oggi = Local::now().date_naive();
        let qui = st.get_page() == super::P_GROUP;
        if qui && !self.sday.in_squadra {
            self.sday.chiedi_fino = now + 60;
        }
        self.sday.in_squadra = qui;
        let Some(week) = self.sday_domanda(oggi) else { return st.set_sday_chi("".into()) };
        let detto = self.sday_mia(week).map(|r| studyday::ci_sei(week, &r.no, oggi));
        let (title, sub) = match &detto {
            Some(d) => ("Study day: chi c’è", d.as_str()),
            None if week > lunedi(oggi) => ("Study day: quando ci sei?", "Settimana prossima"),
            None => ("Study day: quando ci sei?", "Questa settimana"),
        };
        st.set_sday_chi_title(title.into());
        st.set_sday_chi(sub.into());
        st.set_sday_chi_ok(detto.is_some());
        let da_fare = detto.is_none() && self.sday.s.rimandato != chiave(oggi);
        if qui && da_fare && now < self.sday.chiedi_fino && self.sday_libero() {
            self.sday.chiedi_fino = 0;
            self.sday_apri_presenze();
        }
    }

    /// Prova: come se oggi si chiedesse della settimana di `d`.
    #[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn sday_prova_quando(&mut self, d: Option<NaiveDate>) {
        let next = lunedi(Local::now().date_naive()) + chrono::Duration::days(7);
        self.sday.forzata = Some(d.map_or(next, lunedi));
        self.sday.at = 0;
        self.sday_conta(Self::now_secs());
        self.sday_apri_presenze();
    }

    /// Prova: i compagni risultano aggiornati e rispondono (il primo sempre, il secondo non giovedì
    /// e sabato, gli altri niente).
    #[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn sday_prova_risposte(&mut self) {
        let week = self.sday.forzata.unwrap_or_else(|| lunedi(Local::now().date_naive()));
        let [_, _, _, gio, _, sab, _] = studyday::giorni(week).map(chiave);
        let (now, me) = (Self::now_secs(), self.user_id());
        let Some(g) = self.groups.active_mut() else { return };
        for (i, (_, m)) in g.members.iter_mut().filter(|(u, _)| **u != me).enumerate() {
            let no = if i == 0 { vec![] } else { vec![gio.clone(), sab.clone()] };
            let r = (i < 2).then(|| Risposta { week: chiave(week), at: now, no });
            for s in m.devices.values_mut().map(|d| &mut d.status).chain(std::iter::once(&mut m.status)) {
                let sday = s.sday.get_or_insert_default();
                sday.v = studyday::VERSIONE;
                sday.risposte = r.clone().into_iter().collect();
            }
        }
        self.sday.at = 0;
        self.refresh_group();
    }

    /// La scelta fatta: si firma, si tiene e parte agli altri.
    pub(super) fn sday_scegli(&mut self, d: NaiveDate, posto: &str, tract: String) -> bool {
        let now = Self::now_secs();
        let uid = self.user_id();
        let week = chiave(lunedi(Local::now().date_naive()));
        let place: String = posto.chars().take(40).collect();
        let Some(g) = self.groups.active_mut() else { return false };
        let (code, pk) = (g.code.clone(), g.my_pk());
        let c = Choice { week, day: chiave(d), place, tract, uid: uid.clone(), at: now, ..Default::default() };
        let Some(c) = c.sign(&code, &g.my_sk) else { return false };
        let prima = self.sday.s.clone();
        let sq = self.sday.s.gruppi.entry(code.clone()).or_default();
        sq.book.key(&uid, &pk, true);
        let ok = sq.book.add(&code, &c, now);
        self.sday_salva(&prima);
        self.sday.at = 0;
        self.sday.tocca = false;
        self.hist_sent = 0;
        self.group_send();
        self.refresh_group();
        ok
    }

    /// Quanto ho studiato oggi, compreso adesso.
    pub(super) fn sday_secondi(&self) -> u64 {
        let ora = self.study_since.map_or(0, |t| (Self::now_secs() - t).max(0) as u64);
        self.study_log.combined().day(Local::now().date_naive()) + ora
    }

    /// Le scritte in Squadra e in Home.
    pub(super) fn sday_mostra(&mut self, now: i64) {
        self.sday_conta(now);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let oggi = Local::now().date_naive();
        st.set_sday_strada(self.sday_strada());
        st.set_sday_on(self.sday_acceso());
        let mut v = (0, String::new(), String::new());
        let mut home = String::new();
        let mut sotto_home = "";
        let mut posso = -1;
        let mut barra = -1.0;
        let ultimo = self.sday.ultimo.clone();
        if !self.sday_acceso() {
            // spento: niente scritte (il bonus del giorno resta)
        } else if self.sday_da_solo() {
            let secs = self.sday_secondi();
            let resta = studyday::RECOVER_MAX.saturating_sub(secs);
            let dove = ultimo.as_ref().map(|p| verso(&p.place)).unwrap_or_default();
            v = if resta > 0 {
                let t = durata(resta as f64);
                (3, format!("Oggi rifai la strada {dove}"), format!("×1,25, in concentrazione ×2,75 · ancora {t}"))
            } else {
                (3, "Study day recuperato".into(), "Da qui i punti sono quelli di sempre".into())
            };
            home = v.1.clone();
            sotto_home = if resta > 0 { "×1,25, in concentrazione ×2,75" } else { "" };
        } else if let Some(p) = self.sday.plan.clone() {
            let d = data(&p.day).unwrap_or(oggi);
            let da = self.sday_nome(&p.by);
            if d == oggi {
                let (meta, fatti) = self.sday.meta;
                let sotto = if meta > 0 {
                    barra = (fatti as f64 / meta as f64).min(1.0);
                    let f = |s: u64| durata(s as f64);
                    if fatti >= meta {
                        format!("Meta della squadra raggiunta: {}", f(fatti))
                    } else {
                        format!("Squadra: {} su {}", f(fatti), f(meta))
                    }
                } else {
                    String::new()
                };
                v = (3, format!("Oggi si va {} · ×1,5", verso(&p.place)), sotto);
                home = format!("Oggi si va {}", verso(&p.place));
                sotto_home = "×1,5 tutto il giorno, ×3,5 in concentrazione";
            } else if d > oggi {
                let t = format!("{} si va {}", maiuscola(giorno(d)), verso(&p.place));
                let s = if da.is_empty() { "Una strada già fatta insieme".into() } else { format!("Scelto da {da}") };
                v = (2, t, s);
                posso = i32::from(self.sday.s.off.get(&p.day).is_some_and(|x| x.0));
            }
        } else if self.sday.tocca {
            let t = if self.sday.supplente { "Questa volta scegli tu" } else { "Tocca a te: study day" };
            v = (1, t.into(), "Scegli il giorno e la strada entro stasera".into());
            home = t.into();
            sotto_home = "Entro stasera";
        } else if self.sday.attesa {
            v = (2, "Study day in arrivo".into(), "Chi ha vinto la settimana sta scegliendo la strada".into());
        }
        if v.0 == 0 || (v.0 == 2 && self.sday.plan.is_none()) || self.sday_passato(oggi) {
            if let (Recover::Until(fino), Some(u), true) = (self.sday_recupero(), &ultimo, self.sday_acceso()) {
                if !self.sday_da_solo() {
                    let s = format!("×1,25, in concentrazione ×2,75, per 2 ore. Entro {}", giorno(fino));
                    v = (4, format!("Recupera lo study day: {}", u.place), s);
                }
            }
        }
        st.set_sday_kind(v.0);
        st.set_sday_title(ss(v.1));
        st.set_sday_sub(ss(v.2));
        st.set_sday_home(ss(home));
        st.set_sday_home_sub(sotto_home.into());
        st.set_sday_off(posso);
        st.set_sday_bar(barra as f32);
        self.sday_chi(now);
    }

    fn sday_passato(&self, oggi: NaiveDate) -> bool {
        self.sday.plan.as_ref().is_some_and(|p| data(&p.day).is_some_and(|d| d < oggi))
    }

    pub(super) fn sday_nome(&mut self, uid: &str) -> String {
        if uid.is_empty() {
            return String::new();
        }
        if uid == self.user_id() {
            return "te".into();
        }
        let g = self.groups.active();
        g.and_then(|g| g.members.get(uid)).map(|m| m.status.name.clone()).unwrap_or_default()
    }

    /// Per il foglio della scelta: «2/3» sotto ogni giorno, i nomi e il giorno da proporre.
    /// Finché nessuno ha risposto, il numero non si scrive dove direbbe chi manca.
    pub(super) fn sday_scelta_chi(&self, fra: (usize, usize)) -> ([String; 7], [String; 7], usize) {
        let now = Self::now_secs();
        let g = studyday::giorni(lunedi(Local::now().date_naive()));
        let p = g.map(|d| Presenze::di(&self.sday.gente, d, now));
        // la propria non conta: in due, «1/2» direbbe che l'altro ha un impegno
        let risposto = p.iter().any(|p| p.si.iter().chain(&p.no).any(|n| n != studyday::TU));
        let quanti = |p: &Presenze| {
            let (k, n) = (p.possono, p.totale());
            if !risposto && (n <= 2 || k <= 1) {
                String::new()
            } else {
                format!("{k}/{n}")
            }
        };
        let meglio = studyday::migliore(p.each_ref().map(|p| p.possono), fra);
        (p.each_ref().map(quanti), p.each_ref().map(Presenze::righe), meglio)
    }

    /// Le scritte della gara quando si corre sulla strada: (tabellone, riga della notifica).
    pub(super) fn sday_gara(&self, pts: f64, pos: usize, membri: usize) -> Option<(String, String)> {
        let via = self.sday_via()?;
        let q = via.road.spot(pts);
        let l = f64::from(via.tract.m);
        let resta = if q.back { q.s } else { l - q.s };
        let (da, a) = if q.back { (&via.tract.a, &via.tract.da) } else { (&via.tract.da, &via.tract.a) };
        let chip = format!("P{pos} · {} {a}", km(resta));
        let squadra = if membri > 1 { format!(" · {pos}° in squadra") } else { String::new() };
        Some((chip, format!("{da} → {a} · mancano {}{squadra}", km(resta))))
    }

    /// Prova a schermo: il tratto del file `f` come study day di oggi.
    #[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn sday_prova(&mut self, json: &[u8]) {
        self.sday_leggi();
        let Some(parti) = studyday::pack(json) else { return self.toast("Tratto non valido") };
        let Some(h) = self.sday_archivia(&parti) else { return };
        let Some(v) = Via::apri(&h, json) else { return self.toast("Tratto non valido") };
        let oggi = Local::now().date_naive();
        let (day, place) = (chiave(oggi), v.tract.a.clone());
        self.sday.s.mio = (chiave(lunedi(oggi)), day.clone());
        self.sday.plan = Some(Plan { week: chiave(lunedi(oggi)), day, place, tract: h, by: String::new() });
        self.sday.via = Some(Rc::new(v));
        self.sday.demo = true;
        self.refresh_group();
    }
}

/// Il giorno di qui di un istante.
fn giorno_di(t: i64) -> Option<NaiveDate> {
    Local.timestamp_opt(t, 0).single().map(|d| d.date_naive())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scritte() {
        assert_eq!(verso("Ancona"), "ad Ancona");
        assert_eq!(verso("Sapri"), "a Sapri");
        assert_eq!(km(8_430.0), "8,4 km");
        assert_eq!(km(147_300.0), "147 km");
        assert_eq!(maiuscola("giovedì"), "Giovedì");
        let d = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        assert_eq!((giorno(d), chiave(lunedi(d))), ("giovedì", "2026-12-21".into()));
    }
}
