//! Studio di gruppo: gruppi privati a cui ci si unisce con un invito, tempo di studio di
//! ciascuno in tempo reale e classifica. Ogni giro del circuito è un blocco di studio
//! ([`LAP_SECS`]); chi è in pausa sta ai box.
//!
//! I membri di un gruppo formano una stanza (come la sincronizzazione, vedi [`crate::p2p`])
//! ricavata dal codice del gruppo, e si mandano il proprio stato ([`Status`]) ogni pochi
//! secondi. Ogni dispositivo ricorda l'ultimo stato visto di ciascuno, così la classifica
//! resta anche quando gli altri non sono collegati.
//!
//! ```text
//! <base>/groups.json      gruppi, membri e ultimo stato visto
//! <base>/study_log.json   secondi di studio per giorno (cronometro della scheda Gruppo)
//! ```

use crate::vfs;
use chrono::{Datelike, Duration, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Durata di un giro del circuito: 1 minuto di studio.
pub const LAP_SECS: u64 = 60;
/// Tratto di studio più lungo che si conta senza che il dispositivo si rifaccia vivo.
const MAX_RUN: i64 = 6 * 3600;
/// Giorni della mappa di calore mandati agli altri (12 settimane).
pub const HIST_DAYS: usize = 84;
/// Giorni per cui si manda anche su cosa si è studiato (il mese del calendario del gruppo).
pub const WHAT_DAYS: usize = 42;
/// Attività ricordate per giorno (le più lunghe).
const WHAT_TOP: usize = 3;
/// Indirizzo della web app: gli inviti sono link a questa pagina (si aprono anche nell'app).
pub const APP_URL: &str = "https://nernerone.github.io/tremendouspreparator/";
/// Colori delle macchinine (ARGB).
pub const CAR_COLORS: &[u32] = &[
    0xffe53935, 0xff1e88e5, 0xff43a047, 0xfffdd835, 0xff8e24aa, 0xfffb8c00, 0xff00acc1, 0xffd81b60, 0xff6d4c41,
    0xff546e7a,
];

const GROUPS_FILE: &str = "groups.json";
const LOG_FILE: &str = "study_log.json";

/// Cosa sta facendo un membro.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Idle,
    Studying,
    Pause,
}

/// Stato che ogni membro manda al gruppo.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Status {
    pub name: String,
    pub color: u32,
    /// skin della monoposto (vista a pixel), vuota = quella di base; chi la riceve la controlla
    /// contro l'elenco delle skin e se non la conosce usa quella di base
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub skin: String,
    /// abiti del pilota (id separati da virgole, vedi `prep_px::models::abiti`), vuoto = di serie;
    /// viaggiano con la skin
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub abiti: String,
    pub state: State,
    /// secondi di studio del giorno `day` fino all'istante `at`
    pub today: u64,
    pub week: u64,
    pub total: u64,
    /// giorno a cui si riferisce `today` (YYYY-MM-DD) e lunedì della settimana di `week`
    pub day: String,
    /// istante (secondi Unix) in cui i numeri erano esatti
    pub at: i64,
    /// lo stesso istante al millesimo, quando lo stato è partito (0 nelle versioni precedenti):
    /// chi lo riceve stima lo scarto degli orologi senza l'errore di un secondo intero
    #[serde(default, skip_serializing_if = "is_zero")]
    pub at_ms: i64,
    /// durata dei pit stop (pause) già finiti nel giorno `day`, in secondi
    #[serde(default)]
    pub pits: Vec<u64>,
    /// inizio del pit stop in corso (secondi Unix), 0 se non è in pausa
    #[serde(default)]
    pub pit_since: i64,
    /// cosa sta studiando (es. «Quiz · Chimica»), vuoto se non si sa
    #[serde(default)]
    pub doing: String,
    /// identificativo dell'utente (uguale su tutti i suoi dispositivi, vedi [`user_id`]);
    /// vuoto nei messaggi delle versioni precedenti (allora vale il dispositivo)
    #[serde(default)]
    pub uid: String,
    /// dispositivo che manda lo stato
    #[serde(default)]
    pub dev: String,
    /// foto profilo (hash, vedi [`photo_hash`]); vuoto = nessuna
    #[serde(default)]
    pub photo: String,
    /// identificativi usati prima da questo utente (es. prima di impostare la password di
    /// sincronizzazione): chi li riceve sposta lì sotto membro, amministratore e rimossi
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prev: Vec<String>,
    /// secondi di studio del mese di `day` (dal primo del mese alle 00:00)
    #[serde(default)]
    pub month: u64,
    /// inizio della sessione di studio in corso (secondi Unix), 0 se non ce n'è: tra i propri
    /// dispositivi ne resta aperta una sola, la prima iniziata
    #[serde(default)]
    pub since: i64,
    /// studio degli ultimi giorni, per la mappa di calore (mandato ogni tanto, non sempre)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hist: Option<Hist>,
    /// profilo: numeri dell'esame attivo (mandato con la mappa di calore)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prof: Option<Prof>,
    /// study day: scelte, giorni in cui non si può, traccia (mandato con la mappa di calore)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sday: Option<Box<crate::studyday::Sday>>,
    /// punti (vedi [`crate::score`]) di oggi, settimana, mese e in tutto, all'istante `at`
    #[serde(default)]
    pub pts: [f64; 4],
    /// moltiplicatore in corso (0 nelle versioni senza punteggio = ×1) ed effetti visibili
    #[serde(default)]
    pub mult: f32,
    #[serde(default)]
    pub fx: u8,
    /// intensità del ritmo (0..1)
    #[serde(default)]
    pub level: f32,
    /// parte degli obiettivi di oggi fatti (0..1): coriandoli in proporzione
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub plan: f32,
    /// concentrazione attiva su questo dispositivo: vale anche per la sessione di studio aperta
    /// su un altro dispositivo dello stesso utente (i moltiplicatori si sommano)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focus: bool,
    /// fine della concentrazione di questo dispositivo (secondi Unix, 0 se non c'è): solo tra i
    /// propri dispositivi, per unirsi alla stessa concentrazione da un altro
    #[serde(default, skip_serializing_if = "is_zero")]
    pub focus_until: i64,
    /// solo tra i propri dispositivi: «Termina» premuto qui mentre la sessione di studio è
    /// aperta su un altro proprio dispositivo; vale l'inizio (`since`) di quella sessione, che
    /// là si chiude come col suo «Termina» (0 = nessuna richiesta)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stop: i64,
    /// chiave pubblica di questo utente per il gruppo (vedi [`crate::gate`]): nei gruppi ancora
    /// aperti l'amministratore la registra, così chiudendo il gruppo può dare la chiave a tutti
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gpk: String,
    /// malus visibili agli altri, fino a quando (secondi Unix): paracadute (concentrazione rotta
    /// a forza, ×0,5) e cortocircuito (bandiera gialla: «Termina» col blocco attivo)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub chute_until: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub short_until: i64,
    /// la parte dei numeri qui sopra dovuta alla sessione in corso (vedi [`SessPart`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sess: Option<SessPart>,
    /// solo tra i propri dispositivi: sessioni finite di recente (inizio, fine), per contare una
    /// volta sola il tempo studiato insieme appena ci si ritrova (vedi [`StudyLog::overlap_undo`])
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<(i64, i64)>,
}

impl Status {
    /// La concentrazione di quel dispositivo è arrivata alla fine (o manca meno di un minuto): il
    /// «Termina» che manda da lì non è un'uscita in anticipo.
    pub fn focus_finished(&self, now: i64) -> bool {
        self.focus_until > 0 && now >= self.focus_until - 60
    }
    /// Chi studia per conto suo («Tranquillo», o gara spenta): agli altri risulta al paddock, e
    /// arrivano solo i punti.
    pub fn unseen(&mut self) {
        self.state = State::Idle;
        self.doing.clear();
        self.since = 0;
        self.pit_since = 0;
        self.focus = false;
        self.chute_until = 0;
        self.short_until = 0;
        self.mult = 1.0;
        self.fx = 0;
    }
}

/// Numeri del profilo per l'esame su cui si studia; a zero le funzioni non usate (che il
/// profilo non mostra).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Prof {
    /// nome dell'esame (pacchetto caricato)
    pub exam: String,
    /// risposte ai quiz oggi e in tutto, e quante giuste
    pub q_today: u32,
    pub q_today_ok: u32,
    pub q_all: u32,
    pub q_all_ok: u32,
    /// simulazioni d'esame fatte
    pub sims: u32,
    /// flashcard ripassate oggi e in tutto
    pub cards_today: u32,
    pub cards_all: u32,
    /// obiettivi di oggi completati e fissati (0 = non usati)
    pub goals_done: u32,
    pub goals_total: u32,
    /// risposte e carte della settimana che parte dal lunedì `week` (vedi [`crate::together`]);
    /// vuoto nelle versioni precedenti
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub week: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub reps_week: u32,
}

/// Secondi di studio per giorno: `secs[0]` è il giorno `day`, `secs[i]` quello di `i` giorni prima.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Hist {
    pub day: String,
    pub secs: Vec<u32>,
    /// su cosa (attività, secondi), per i primi [`WHAT_DAYS`] giorni
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub what: Vec<Vec<(String, u32)>>,
    /// punti per giorno, allineati a `secs` (vuoto nelle versioni precedenti: un punto al secondo)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pts: Vec<u32>,
    /// punti sotto zero per giorno, allineati a `secs` (su questo dispositivo dopo una
    /// concentrazione unita e interrotta qui: i punti erano sull'altro). Si tolgono nella somma
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neg: Vec<u32>,
}

impl Hist {
    /// I giorni riallineati su `today` (`[0]` = oggi), lunghi [`HIST_DAYS`].
    pub fn on(&self, today: NaiveDate) -> Vec<u32> {
        let Ok(d) = NaiveDate::parse_from_str(&self.day, "%Y-%m-%d") else { return vec![0; HIST_DAYS] };
        let off = (today - d).num_days();
        (0..HIST_DAYS as i64)
            .map(|i| if i - off < 0 { 0 } else { self.secs.get((i - off) as usize).copied().unwrap_or(0) })
            .collect()
    }

    /// Punti per giorno riallineati su `today` come [`Hist::on`]; senza punti (versioni
    /// precedenti) un punto al secondo.
    pub fn pts_on(&self, today: NaiveDate) -> Vec<u32> {
        if self.pts.is_empty() {
            return self.on(today);
        }
        let Ok(d) = NaiveDate::parse_from_str(&self.day, "%Y-%m-%d") else { return vec![0; HIST_DAYS] };
        let off = (today - d).num_days();
        (0..HIST_DAYS as i64)
            .map(|i| if i - off < 0 { 0 } else { self.pts.get((i - off) as usize).copied().unwrap_or(0) })
            .collect()
    }

    /// Punti per giorno con il segno (vedi [`Hist::neg`]), riallineati come [`Hist::pts_on`].
    pub fn pts_signed(&self, today: NaiveDate) -> Vec<i64> {
        let mut v: Vec<i64> = self.pts_on(today).into_iter().map(i64::from).collect();
        if !self.neg.is_empty() {
            if let Ok(d) = NaiveDate::parse_from_str(&self.day, "%Y-%m-%d") {
                let off = (today - d).num_days();
                for (i, x) in v.iter_mut().enumerate() {
                    let k = i as i64 - off;
                    if k >= 0 {
                        *x -= i64::from(self.neg.get(k as usize).copied().unwrap_or(0));
                    }
                }
            }
        }
        v
    }

    /// Su cosa si è studiato `i` giorni prima di `today`.
    pub fn what_on(&self, today: NaiveDate, i: usize) -> Vec<(String, u32)> {
        let Ok(d) = NaiveDate::parse_from_str(&self.day, "%Y-%m-%d") else { return vec![] };
        let k = i as i64 - (today - d).num_days();
        if k < 0 {
            return vec![];
        }
        self.what.get(k as usize).cloned().unwrap_or_default()
    }
}

/// Le attività più lunghe, dalla più lunga.
fn top(map: &BTreeMap<String, u64>) -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = map.iter().map(|(k, x)| (k.clone(), (*x).min(u32::MAX as u64) as u32)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(WHAT_TOP);
    v
}

/// L'istante `now` e l'inizio esatto (mezzanotte locale) del giorno, della settimana (lunedì)
/// e del mese che lo contengono: «oggi», «settimana» e «mese» vanno da lì fino a `now`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    pub now: i64,
    pub today: NaiveDate,
    pub day0: i64,
    pub week0: i64,
    pub month0: i64,
}

/// Mezzanotte del giorno `d` nel fuso `tz` (dove l'ora legale salta la mezzanotte, il primo
/// istante del giorno).
fn midnight<Tz: TimeZone>(tz: &Tz, d: NaiveDate) -> i64 {
    (0..3)
        .find_map(|h| tz.from_local_datetime(&d.and_hms_opt(h, 0, 0)?).earliest().map(|x| x.timestamp()))
        .unwrap_or_else(|| d.and_hms_opt(0, 0, 0).map(|x| x.and_utc().timestamp()).unwrap_or(0))
}

impl Clock {
    pub fn new<Tz: TimeZone>(now: i64, tz: &Tz) -> Clock {
        let today = tz.timestamp_opt(now, 0).earliest().map(|d| d.date_naive()).unwrap_or_default();
        Clock {
            now,
            today,
            day0: midnight(tz, today),
            week0: midnight(tz, monday(today)),
            month0: midnight(tz, today.with_day(1).unwrap_or(today)),
        }
    }

    /// Con il fuso del dispositivo.
    pub fn local(now: i64) -> Clock {
        Clock::new(now, &chrono::Local)
    }
}

/// Secondi del tratto `start..end` che cadono dopo `from`.
fn part(start: i64, end: i64, from: i64) -> u64 {
    (end - start.max(from)).max(0) as u64
}

fn same_month(a: NaiveDate, b: NaiveDate) -> bool {
    (a.year(), a.month()) == (b.year(), b.month())
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Stato di un dispositivo di un membro e quando si è fatto sentire.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DevStatus {
    pub status: Status,
    pub last_seen: i64,
    /// true se l'ultimo stato salvato viene solo da una scheda ripetuta (non dal dispositivo dal vivo)
    #[serde(default, skip_serializing_if = "is_false")]
    pub from_card: bool,
    /// scarto tra il nostro orologio e quello del dispositivo (nostro − suo, secondi), stimato
    /// all'arrivo di ogni stato dal vivo: i suoi istanti si leggono nel nostro tempo, così punti
    /// e tempo salgono regolari anche se gli orologi non sono allineati
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skew: i64,
    /// la stessa stima al millesimo (0 negli stati salvati da versioni precedenti): `skew` ne è
    /// l'arrotondamento al secondo, il resto corregge i punti di chi è in pista
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skew_ms: i64,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

impl DevStatus {
    /// Lo stato con gli istanti portati sul nostro orologio.
    pub fn local(&self) -> Status {
        let mut s = self.status.clone();
        if self.skew != 0 {
            s.at = s.at.saturating_add(self.skew);
            if s.pit_since > 0 {
                s.pit_since = s.pit_since.saturating_add(self.skew);
            }
            if s.since > 0 {
                s.since = s.since.saturating_add(self.skew);
            }
        }
        // la parte sotto il secondo: il suo istante cade un po' dopo quello arrotondato, quindi
        // a chi è in pista si toglie quanto vale quel pezzo (poi lo si riconta andando avanti)
        let rest = self.skew_ms - self.skew.saturating_mul(1000);
        if s.state == State::Studying && rest != 0 && s.mult > 0.0 && self.skew_ms != 0 {
            let d = rest as f64 / 1000.0 * mult_of(&s);
            for p in &mut s.pts {
                *p -= d;
            }
        }
        s
    }
}

/// Nuova stima dello scarto degli orologi (millesimi) da quella di prima e dalla differenza
/// appena misurata (`raw`, il nostro adesso meno il suo). Il ritardo della rete (o uno stato
/// rimasto in coda) può solo allungare la differenza: lo scarto vero è vicino al minimo visto,
/// quindi un valore più basso vale subito. Uno più alto di oltre 2 s (orologio corretto nel
/// frattempo) si avvicina a passi di 3 s; entro 2 s resta quello di prima, così gli istanti
/// mostrati (pit stop, inizio sessione) non ballano.
fn next_skew_ms(old: Option<i64>, raw: i64) -> i64 {
    match old {
        Some(old) if raw < old => raw,
        Some(old) if raw - old <= 2000 => old,
        Some(old) => old + (raw - old).min(3000),
        None => raw,
    }
}

/// Scarto massimo (secondi) stimato tra il nostro orologio e quello di un altro proprio
/// dispositivo su `Sess::Sync` (allineato a `p2p::MAX_EPHEMERAL_AGE`).
pub const MAX_OWN_SKEW: i64 = 1800;

/// Stima dello scarto orologio (`nostro - suo`) di un altro proprio dispositivo su `Sess::Sync`.
/// Aggancia subito al primo campione o se `now < live_at` o `raw < skew_ms`.
/// Un salto verso l'alto `> 5 s` richiede 2 campioni live concordi entro `5 s`, distanziati
/// almeno `5 s` in ricezione e `3 s` nell'orologio del mittente (max `60 s` di distanza),
/// prendendo il minimo dei due.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnSkew {
    pub skew_ms: i64,
    pub live_at: i64,
    pub has_sample: bool,
    confirmed: bool,
    pending: Option<(i64, i64, i64)>,
    base_at: Option<(i64, i64)>,
}

impl OwnSkew {
    pub fn update(&mut self, now_ms: i64, sender_ms: i64) -> i64 {
        let now = now_ms.div_euclid(1000);
        let lim = MAX_OWN_SKEW * 1000;
        let raw = (now_ms - sender_ms).clamp(-lim, lim);
        if !self.has_sample || now < self.live_at {
            self.skew_ms = raw;
            self.has_sample = true;
            self.confirmed = raw <= 15_000;
            self.pending = None;
            self.base_at = Some((now_ms, sender_ms));
            self.live_at = now;
        } else if raw < self.skew_ms {
            let close = self.skew_ms - raw <= 5_000;
            let spaced = self.base_at.is_some_and(|(t, s)| now_ms - t >= 5_000 && sender_ms - s >= 3_000);
            if close && spaced {
                self.confirmed = true;
            } else if !close {
                self.confirmed = raw <= 15_000;
                self.base_at = Some((now_ms, sender_ms));
            }
            self.skew_ms = raw;
            self.pending = None;
            self.live_at = now;
        } else if raw - self.skew_ms > 5_000 {
            match self.pending {
                Some((prev, prev_now, prev_sender))
                    if now_ms - prev_now >= 5_000
                        && now_ms - prev_now <= 60_000
                        && sender_ms - prev_sender >= 3_000
                        && (raw - prev).abs() <= 5_000 =>
                {
                    self.skew_ms = prev.min(raw);
                    self.confirmed = true;
                    self.pending = None;
                    self.base_at = Some((now_ms, sender_ms));
                    self.live_at = now;
                }
                Some((prev, prev_now, _)) if now_ms - prev_now < 5_000 && raw < prev => {
                    self.pending = Some((raw, now_ms, sender_ms));
                }
                Some((_, prev_now, _)) if now_ms - prev_now < 5_000 => {}
                _ => {
                    self.pending = Some((raw, now_ms, sender_ms));
                }
            }
        } else {
            self.pending = None;
            if !self.confirmed && self.base_at.is_some_and(|(t, s)| now_ms - t >= 5_000 && sender_ms - s >= 3_000) {
                self.confirmed = true;
            }
            self.live_at = now;
        }
        self.secs()
    }

    /// Scarto in secondi (arrotondamento simmetrico per latenza tipica).
    pub fn secs(&self) -> i64 {
        if !self.has_sample {
            0
        } else {
            (self.skew_ms + 500).div_euclid(1000)
        }
    }

    /// Converte un istante dell'orologio dell'altro dispositivo nel nostro.
    pub fn shift(&self, t: i64) -> i64 {
        if t > 0 {
            t.saturating_add(self.secs())
        } else {
            0
        }
    }

    /// `true` se abbiamo una misura live più recente di `max_age` secondi.
    pub fn fresh(&self, now: i64, max_age: i64) -> bool {
        self.has_sample && now >= self.live_at && now - self.live_at < max_age
    }

    /// `true` se la misura è fresca, confermata e senza salto in sospeso.
    pub fn settled(&self, now: i64, max_age: i64) -> bool {
        self.fresh(now, max_age) && self.confirmed && self.pending.is_none()
    }
}

/// Copia `status` convertendo i suoi istanti dall'orologio dell'altro proprio dispositivo al
/// nostro (+`skew`). NON sposta mai `status.stop`, che è un token esatto di `session_start`
/// nell'orologio del destinatario.
pub fn shift_status(status: &Status, skew: i64) -> Status {
    let mut s = status.clone();
    if skew == 0 {
        return s;
    }
    let sh = |t: i64| if t > 0 { t.saturating_add(skew) } else { t };
    s.at = sh(s.at);
    if s.at_ms > 0 {
        s.at_ms = s.at_ms.saturating_add(skew.saturating_mul(1000));
    }
    s.pit_since = sh(s.pit_since);
    s.since = sh(s.since);
    s.focus_until = sh(s.focus_until);
    s.chute_until = sh(s.chute_until);
    s.short_until = sh(s.short_until);
    for (a, b) in &mut s.spans {
        if *a > 0 && *b > *a {
            *a = a.saturating_add(skew);
            *b = b.saturating_add(skew);
        }
    }
    s
}

/// Un membro del gruppo (un utente, con uno o più dispositivi).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Member {
    /// stato più recente ricevuto (da uno qualsiasi dei suoi dispositivi)
    pub status: Status,
    /// ultima volta che si è fatto sentire (secondi Unix)
    pub last_seen: i64,
    /// stato di ciascun dispositivo: il tempo di studio è la somma
    #[serde(default)]
    pub devices: BTreeMap<String, DevStatus>,
}

/// Da quanto tempo (secondi) un dispositivo che tace è considerato non collegato.
pub const ONLINE_SECS: i64 = 45;
/// Chi era in pista (o ai box) e tace da poco resta in gara: un telefono in background o una
/// rete che salta per un attimo non lo tolgono dalla pista al primo stato perso. Chi esce con
/// «Termina» lo dice (stato fermo) e sparisce subito.
pub const TRACK_GRACE_SECS: i64 = 180;

impl Member {
    /// Registra lo stato arrivato da un dispositivo.
    pub fn update(&mut self, dev: &str, status: Status, now: i64) {
        self.update_ms(dev, status, now.saturating_mul(1000));
    }

    /// Come [`Member::update`], con il nostro adesso al millesimo (`now_ms`).
    pub fn update_ms(&mut self, dev: &str, mut status: Status, now_ms: i64) {
        let now = now_ms.div_euclid(1000);
        // la mappa di calore arriva solo ogni tanto: resta quella di prima
        if status.sday.is_none() {
            status.sday = self.devices.get(dev).and_then(|d| d.status.sday.clone());
        }
        if status.hist.is_none() {
            status.hist = self.devices.get(dev).and_then(|d| d.status.hist.clone());
        }
        if status.prof.is_none() {
            status.prof = self.devices.get(dev).and_then(|d| d.status.prof.clone());
        }
        // uno stato dal vivo descrive il dispositivo «adesso»: la differenza tra il nostro adesso e
        // il suo è lo scarto degli orologi (più il ritardo della rete), al millesimo se lo manda
        let at_ms = if status.at_ms.div_euclid(1000) == status.at { status.at_ms } else { status.at * 1000 };
        let lim = MAX_INFO_SKEW * 1000;
        let raw = if now > 0 && status.at > 0 { (now_ms - at_ms).clamp(-lim, lim) } else { 0 };
        // stima di prima (quelle salvate da versioni precedenti hanno solo i secondi). Una scheda
        // ripetuta arrivata nel frattempo tiene la stima fatta con gli stati dal vivo: ripartire
        // da una sola misura la allungherebbe del ritardo di quel messaggio. Un dispositivo visto
        // solo per schede non ne ha ancora una
        let known = |d: &&DevStatus| !d.from_card || d.skew_ms != 0 || d.skew != 0;
        let old = self.devices.get(dev).filter(known).map(|d| {
            if d.skew_ms == 0 && d.skew != 0 {
                d.skew * 1000
            } else {
                d.skew_ms
            }
        });
        let skew_ms = next_skew_ms(old, raw);
        // al secondo di sotto (e il resto, 0..1 s, ai punti, vedi `local`): così il suo istante
        // portato da noi non cade mai dopo il nostro adesso, e appena arrivato lo stato vale
        // esattamente i suoi punti (arrotondando in su, per quasi un secondo sarebbe andato avanti)
        let skew = skew_ms.div_euclid(1000);
        self.devices.insert(
            dev.to_string(),
            DevStatus { status: status.clone(), last_seen: now, from_card: false, skew, skew_ms },
        );
        self.status = status;
        self.last_seen = now;
    }

    /// Stati dei dispositivi con «collegato» (i membri salvati da versioni precedenti hanno
    /// solo `status`).
    pub fn device_list(&self, c: &Clock) -> Vec<(Status, bool)> {
        if self.devices.is_empty() {
            return vec![frozen(&self.status, self.last_seen, c)];
        }
        self.devices.values().map(|d| frozen(&d.local(), d.last_seen, c)).collect()
    }
}

/// Lo stato di un dispositivo e se è collegato. Chi non si fa più sentire smette di contare
/// all'ultima volta che è stato visto (non continua a «studiare» per ore).
pub fn frozen(s: &Status, last_seen: i64, c: &Clock) -> (Status, bool) {
    let quiet = c.now - last_seen;
    if quiet < ONLINE_SECS || (s.state != State::Idle && quiet < TRACK_GRACE_SECS) {
        return (s.clone(), true);
    }
    let mut f = s.clone();
    let to = last_seen.max(f.at);
    let (t, w, m, tot) = advance(s, to, c);
    f.pts = advance_pts(s, to, c);
    f.today = t;
    f.week = w;
    f.month = m;
    f.total = tot;
    // i pit stop sono del giorno dello stato: di ieri non valgono per oggi
    if f.day != c.today.format("%Y-%m-%d").to_string() {
        f.pits.clear();
    }
    f.day = c.today.format("%Y-%m-%d").to_string();
    f.at = to;
    f.at_ms = 0;
    f.state = State::Idle;
    (f, false)
}

/// Stato complessivo di un utente a partire da quelli dei suoi dispositivi, aggiornato a `now`:
/// i tempi si sommano (ogni dispositivo conta solo il proprio studio); in pista se almeno un
/// dispositivo collegato studia, al pit stop se almeno uno è in pausa. Nome, colore e foto
/// vengono dal dispositivo sentito più di recente. Restituisce anche «collegato».
pub fn combine(devs: &[(Status, bool)], c: &Clock) -> (Status, bool) {
    let (now, today) = (c.now, c.today);
    let Some(latest) = devs.iter().max_by_key(|(s, _)| s.at) else { return (Status::default(), false) };
    let mut out = latest.0.clone();
    let (mut t, mut w, mut m, mut tot) = (0, 0, 0, 0);
    let mut pts = [0.0f64; 4];
    let (mut mult, mut fx, mut level, mut plan) = (0.0f32, 0u8, 0.0f32, 0.0f32);
    let mut hist = vec![0u32; HIST_DAYS];
    let mut phist = vec![0i64; HIST_DAYS];
    let mut what: Vec<BTreeMap<String, u64>> = vec![BTreeMap::new(); WHAT_DAYS];
    let mut any_hist = false;
    let mut pits = Vec::new();
    let mut state = State::Idle;
    let mut pit_since = 0;
    let mut doing = String::new();
    // colore: quello del dispositivo che ha aperto la sessione in corso (se c'è)
    let mut session_color: Option<(u32, String, String)> = None;
    // due dispositivi dello stesso utente in sessione insieme (per un momento: senza rete uno
    // non sapeva dell'altro): resta la sessione iniziata prima (a parità, del dispositivo con
    // l'id minore) e quella dell'altro, che cederà, non conta né va avanti
    let keeper = devs
        .iter()
        .filter(|(s, on)| *on && s.state != State::Idle && s.since > 0)
        .map(|(s, _)| (s.since, s.dev.as_str()))
        .min();
    for (s, on) in devs {
        let late =
            *on && s.state != State::Idle && s.since > 0 && keeper.is_some_and(|k| k != (s.since, s.dev.as_str()));
        let part = if late { s.sess.clone().unwrap_or_default() } else { SessPart::default() };
        let q = if late { Status { state: State::Idle, ..s.clone() } } else { s.clone() };
        let (a, b, mm, d) = live(&q, c);
        for ((x, y), z) in pts.iter_mut().zip(live_pts(&q, c)).zip(part.pts) {
            *x += if y >= 0.0 { (y - z).max(0.0) } else { y };
        }
        t = u64::saturating_add(t, a.saturating_sub(part.secs[0]));
        w = u64::saturating_add(w, b.saturating_sub(part.secs[1]));
        m = u64::saturating_add(m, mm.saturating_sub(part.secs[2]));
        tot = u64::saturating_add(tot, d.saturating_sub(part.secs[3]));
        if let Some(h) = &s.hist {
            any_hist = true;
            for (i, (x, y)) in hist.iter_mut().zip(h.on(today)).enumerate() {
                let y = if i == 0 { y.saturating_sub(part.secs[0].min(u32::MAX as u64) as u32) } else { y };
                *x = x.saturating_add(y);
            }
            for (i, (x, y)) in phist.iter_mut().zip(h.pts_signed(today)).enumerate() {
                let y = if i == 0 && y > 0 { (y - part.pts[0].round() as i64).max(0) } else { y };
                *x = x.saturating_add(y);
            }
            for (i, w) in what.iter_mut().enumerate() {
                for (k, v) in h.what_on(today, i) {
                    let e = w.entry(k).or_default();
                    *e = e.saturating_add(v as u64);
                }
            }
        }
        if s.day == today.format("%Y-%m-%d").to_string() {
            pits.extend(s.pits.iter().copied());
        }
        if late {
            continue;
        }
        if *on && s.state != State::Idle && (session_color.is_none() || s.state == State::Studying) {
            session_color = Some((s.color, s.skin.clone(), s.abiti.clone()));
        }
        // moltiplicatore ed effetti: quelli del dispositivo che sta studiando
        if *on && s.state == State::Studying && s.mult >= mult {
            mult = s.mult;
            fx = s.fx;
            level = s.level;
            plan = s.plan;
        }
        if *on && s.state == State::Studying {
            state = State::Studying;
            doing = s.doing.clone();
        } else if *on && s.state == State::Pause && state != State::Studying {
            state = State::Pause;
            pit_since = s.pit_since;
            doing = s.doing.clone();
        }
    }
    out.state = state;
    if let Some((c, k, a)) = session_color {
        out.color = c;
        out.skin = k;
        out.abiti = a;
    }
    out.today = t;
    out.week = w;
    out.month = m;
    out.total = tot;
    out.pts = pts;
    // i punti qui sopra sono già quelli giusti: ×1 se nessuno studia (0 vorrebbe dire «versione
    // senza punteggio» e li si ricalcolerebbe dai secondi)
    out.mult = if mult > 0.0 { mult } else { 1.0 };
    out.fx = fx;
    out.level = level;
    out.plan = plan;
    out.day = today.format("%Y-%m-%d").to_string();
    out.at = now;
    out.at_ms = 0;
    out.chute_until = devs.iter().map(|(s, _)| s.chute_until).max().unwrap_or(0);
    out.short_until = devs.iter().map(|(s, _)| s.short_until).max().unwrap_or(0);
    out.sday = crate::studyday::Sday::merge(devs.iter().filter_map(|(s, _)| s.sday.as_deref()));
    out.hist = any_hist.then(|| Hist {
        day: out.day.clone(),
        secs: hist,
        what: what.iter().map(top).collect(),
        // somma di tutti i dispositivi: sotto zero non si va
        pts: phist.iter().map(|x| (*x).clamp(0, u32::MAX as i64) as u32).collect(),
        neg: vec![],
    });
    // profilo: quello del dispositivo sentito più di recente che lo ha mandato (i progressi
    // sono sincronizzati tra i propri dispositivi, quindi i numeri coincidono)
    out.prof =
        devs.iter().filter(|(s, _)| s.prof.is_some()).max_by_key(|(s, _)| s.at).and_then(|(s, _)| s.prof.clone());
    out.pits = pits;
    out.pit_since = if state == State::Pause { pit_since } else { 0 };
    if !doing.is_empty() {
        out.doing = doing;
    }
    (out, devs.iter().any(|(_, on)| *on))
}

/// Identificativo dell'utente: con nome utente e password della sincronizzazione (gli stessi
/// su tutti i propri dispositivi) è ricavato da questi, così telefono e web app contano come
/// una sola persona; altrimenti è quello del dispositivo.
pub fn user_id(username: &str, password: &str, device: &str) -> String {
    if username.trim().is_empty() || password.len() < 8 {
        return device.to_string();
    }
    let seed = crate::p2p::Room::derive_seed(username, password);
    crate::p2p::Room::user_id_from_seed(&seed)
}

/// Identificativo con la formula delle versioni precedenti (hash veloce di nome utente e
/// password), solo per riprendere la propria identità nei gruppi dopo il passaggio da quelle
/// versioni: i membri dei gruppi lo conoscono già, quindi riusarlo non espone nulla di nuovo.
/// I nuovi utenti usano [`user_id`].
pub fn legacy_user_id(username: &str, password: &str) -> String {
    let h = crate::p2p::sha256_hex(format!("tp-uid\n{}\n{}", username.trim().to_lowercase(), password).as_bytes());
    format!("u{}", &h[..15])
}

/// Come [`pick_user_id`], ma tra due id ricavati dalla password resta il più vecchio (`since`,
/// 0 = da prima che si registrasse): un dispositivo appena installato si allinea all'id che i
/// gruppi già conoscono, così aggiornando nessuno perde gruppi e ruoli.
pub fn pick_user_id_since<'a>(a: &'a str, a_since: i64, b: &'a str, b_since: i64) -> &'a str {
    let derived = |x: &str| x.starts_with('u') && x.len() == 16;
    if derived(a) && derived(b) && a_since != b_since {
        return if a_since < b_since { a } else { b };
    }
    pick_user_id(a, b)
}

/// Tra due identificativi dello stesso utente (due suoi dispositivi) quello da tenere: uno
/// ricavato da nome utente e password (`u…`) vince su quello di un dispositivo, e a parità il
/// minore. Tutti i dispositivi arrivano così allo stesso, in qualunque ordine si incontrino.
pub fn pick_user_id<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.is_empty() {
        return b;
    }
    if b.is_empty() {
        return a;
    }
    let derived = |x: &str| x.starts_with('u') && x.len() == 16;
    match (derived(a), derived(b)) {
        (true, false) => a,
        (false, true) => b,
        _ => a.min(b),
    }
}

/// Hash breve di una foto (nome del file e riferimento nei messaggi).
pub fn photo_hash(bytes: &[u8]) -> String {
    crate::p2p::sha256_hex(bytes)[..16].to_string()
}

const MAX_INFO_SKEW: i64 = 300;

fn hex_enc(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hex_dec<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Genera una coppia di chiavi BIP-340 Schnorr `(sk_hex, pk_hex)` per autenticare l'amministratore del gruppo.
pub fn new_admin_keypair() -> (String, String) {
    let mut b = [0u8; 32];
    loop {
        getrandom::getrandom(&mut b).expect("generatore casuale");
        if let Ok(sk) = k256::schnorr::SigningKey::from_bytes(&k256::FieldBytes::from(b)) {
            let pk = hex_enc(&sk.verifying_key().to_bytes());
            return (hex_enc(&b), pk);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn info_digest(
    code: &str,
    admin: &str,
    name: &str,
    photo: &str,
    removed: &[String],
    at: i64,
    circuit: Option<u32>,
    epoch: u32,
) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    // con il circuito scelto dall'amministratore la firma copre anche quello (v2); senza resta
    // quella di prima (v1); i gruppi su approvazione (epoca > 0) firmano anche l'epoca (v3)
    h.update(if epoch > 0 {
        b"tp-group-info-v3\0".as_slice()
    } else if circuit.is_some() {
        b"tp-group-info-v2\0".as_slice()
    } else {
        b"tp-group-info-v1\0".as_slice()
    });
    let push_str = |h: &mut Sha256, s: &str| {
        h.update((s.len() as u32).to_be_bytes());
        h.update(s.as_bytes());
    };
    push_str(&mut h, code);
    push_str(&mut h, admin);
    push_str(&mut h, name);
    push_str(&mut h, photo);
    h.update((removed.len() as u32).to_be_bytes());
    for r in removed {
        push_str(&mut h, r);
    }
    h.update(at.to_be_bytes());
    if epoch > 0 {
        h.update([u8::from(circuit.is_some())]);
        h.update(circuit.unwrap_or(0).to_be_bytes());
        h.update(epoch.to_be_bytes());
    } else if let Some(c) = circuit {
        h.update(c.to_be_bytes());
    }
    h.finalize().into()
}

/// Decisioni dell'amministratore su chi è tolto o riammesso, firmate a parte (vedi
/// [`Group::roster`]): viaggiano con le impostazioni e le leggono solo i suoi dispositivi.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RosterLog {
    pub marks: BTreeMap<String, Mark>,
    pub sig: String,
}

fn roster_digest(code: &str, at: i64, marks: &BTreeMap<String, Mark>) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"tp-group-roster-v1\0");
    h.update((code.len() as u32).to_be_bytes());
    h.update(code.as_bytes());
    h.update(at.to_be_bytes());
    h.update((marks.len() as u32).to_be_bytes());
    for (u, m) in marks {
        h.update((u.len() as u32).to_be_bytes());
        h.update(u.as_bytes());
        h.update(m.at.to_be_bytes());
        h.update([u8::from(m.out)]);
    }
    h.finalize().into()
}

fn sign_roster(code: &str, at: i64, marks: &BTreeMap<String, Mark>, sk_hex: &str) -> Option<String> {
    let sk_bytes: [u8; 32] = hex_dec(sk_hex.trim())?;
    let sk = k256::schnorr::SigningKey::from_bytes(&k256::FieldBytes::from(sk_bytes)).ok()?;
    let mut aux = [0u8; 32];
    getrandom::getrandom(&mut aux).expect("generatore casuale");
    let sig = sk.sign_raw(&roster_digest(code, at, marks), &aux).ok()?;
    Some(hex_enc(&sig.to_bytes()))
}

fn verify_roster(code: &str, at: i64, log: &RosterLog, pk_hex: &str) -> bool {
    use k256::schnorr::signature::hazmat::PrehashVerifier;
    let (Some(pk), Some(sig)) = (hex_dec::<32>(pk_hex.trim()), hex_dec::<64>(log.sig.trim())) else {
        return false;
    };
    let Ok(vk) = k256::schnorr::VerifyingKey::from_bytes(&k256::FieldBytes::from(pk)) else {
        return false;
    };
    let Ok(sig) = k256::schnorr::Signature::try_from(sig.as_slice()) else {
        return false;
    };
    vk.verify_prehash(&roster_digest(code, at, &log.marks), &sig).is_ok()
}

/// Firma un `GroupMsg::Info` con la chiave privata dell'amministratore.
#[allow(clippy::too_many_arguments)]
pub fn sign_info(
    code: &str,
    admin: &str,
    name: &str,
    photo: &str,
    removed: &[String],
    at: i64,
    circuit: Option<u32>,
    epoch: u32,
    sk_hex: &str,
) -> Option<String> {
    let sk_bytes: [u8; 32] = hex_dec(sk_hex.trim())?;
    let sk = k256::schnorr::SigningKey::from_bytes(&k256::FieldBytes::from(sk_bytes)).ok()?;
    let mut aux = [0u8; 32];
    getrandom::getrandom(&mut aux).expect("generatore casuale");
    let digest = info_digest(code, admin, name, photo, removed, at, circuit, epoch);
    let sig = sk.sign_raw(&digest, &aux).ok()?;
    Some(hex_enc(&sig.to_bytes()))
}

/// Verifica la firma di un `GroupMsg::Info` con la chiave pubblica dell'amministratore.
#[allow(clippy::too_many_arguments)]
pub fn verify_info_sig(
    code: &str,
    admin: &str,
    name: &str,
    photo: &str,
    removed: &[String],
    at: i64,
    circuit: Option<u32>,
    epoch: u32,
    pk_hex: &str,
    sig_hex: &str,
) -> bool {
    use k256::schnorr::signature::hazmat::PrehashVerifier;
    let Some(pk_bytes) = hex_dec::<32>(pk_hex.trim()) else {
        return false;
    };
    let Some(sig_bytes) = hex_dec::<64>(sig_hex.trim()) else {
        return false;
    };
    let Ok(vk) = k256::schnorr::VerifyingKey::from_bytes(&k256::FieldBytes::from(pk_bytes)) else {
        return false;
    };
    let Ok(sig) = k256::schnorr::Signature::try_from(sig_bytes.as_slice()) else {
        return false;
    };
    let digest = info_digest(code, admin, name, photo, removed, at, circuit, epoch);
    vk.verify_prehash(&digest, &sig).is_ok()
}

/// Messaggi del gruppo oltre allo stato di ciascuno.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "g", rename_all = "snake_case")]
pub enum GroupMsg {
    /// impostazioni decise dall'amministratore (chi ha creato il gruppo): nome, foto, membri
    /// rimossi. `at` = quando sono state cambiate (vince la più recente), firmate con `pk`/`sig`.
    Info {
        admin: String,
        name: String,
        photo: String,
        removed: Vec<String>,
        at: i64,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        pk: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        sig: String,
        /// circuito scelto dall'amministratore (assente = uno diverso ogni giorno)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        circuit: Option<u32>,
        /// gruppo su approvazione: epoca della chiave del gruppo in uso (0 = gruppo aperto)
        #[serde(default, skip_serializing_if = "is_zero_u32")]
        epoch: u32,
        /// solo dai dispositivi dell'amministratore: le sue decisioni su chi è tolto o
        /// riammesso, firmate con `at` (le versioni precedenti lo ignorano)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        log: Option<Box<RosterLog>>,
    },
    /// richiesta di entrare (gruppo su approvazione), firmata con la chiave `pk` di chi chiede;
    /// la vede e la decide solo l'amministratore
    JoinReq { pk: String, uid: String, name: String, photo: String, at: i64, sig: String },
    /// chiave del gruppo di un'epoca, cifrata per ciascun destinatario e firmata
    /// dall'amministratore: a chi viene accettato o, cambiando chiave, ai membri rimasti
    Keys { epoch: u32, at: i64, boxes: Vec<crate::gate::KeyBox>, sig: String },
    /// messaggio per i soli membri, cifrato con la chiave del gruppo di `epoch` (vedi [`Inner`])
    Sealed {
        epoch: u32,
        data: String,
        /// impronta corta della chiave usata (solo per la diagnostica: non autenticata, non
        /// decide niente; le versioni di prima non la mandano)
        #[serde(default, skip_serializing_if = "String::is_empty")]
        kid: String,
    },
    /// richiesta di una foto che non si ha (la manda chi ce l'ha)
    PhotoGet { hash: String },
    /// una foto (JPEG in base64; le versioni nuove usano `p2p::Msg::GroupPhoto`)
    Photo { hash: String, data: String },
    /// avviso: «vieni a studiare» a un membro (`to`) o a tutti (`to` vuoto)
    Ping { id: String, from: String, name: String, to: String, at: i64, pit: bool },
    /// schede dei membri (stato, tempi, punti, foto, mappa di calore), ripetute da chi le
    /// conosce o conservate sui relay: arrivano anche quando l'interessato è offline
    Cards { cards: Vec<Card> },
}

/// Contenuto di un `GroupMsg::Sealed`: lo stato di chi lo manda o un altro messaggio del gruppo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "i", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Inner {
    Status { status: Status },
    Msg { msg: GroupMsg },
}

/// Richiesta di entrare in attesa della decisione dell'amministratore.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct JoinRequest {
    pub pk: String,
    pub uid: String,
    pub name: String,
    pub photo: String,
    /// quando è arrivata la prima volta
    pub since: i64,
    /// ultima volta che si è fatta sentire
    pub at: i64,
}

/// Cosa fare con una richiesta di entrare ricevuta.
#[derive(Debug, Clone, PartialEq)]
pub enum RequestResult {
    Ignored,
    /// in attesa della decisione (`true` se nuova)
    Pending(bool),
    /// chi era già membro e ha perso la chiave: gliela si manda subito
    Grant(GroupMsg),
}

/// Al massimo tante richieste in attesa (le più vecchie lasciano il posto).
const MAX_REQUESTS: usize = 30;
/// Una richiesta non ripetuta da tanto si dimentica.
const REQUEST_TTL: i64 = 7 * 86400;

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Ultimo stato noto di un dispositivo di un membro, con quando si è fatto sentire.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Card {
    pub dev: String,
    pub seen: i64,
    pub status: Status,
}

/// Schede ripetute da altri: al massimo questi dispositivi, sentiti negli ultimi giorni.
const CARDS_MAX: usize = 60;
const CARDS_DAYS: i64 = 90;
/// Limiti di cardinalità per proteggere `groups.json` e la UI da flood di membri/dispositivi/schede.
pub const MAX_GROUP_MEMBERS: usize = 200;
pub const MAX_MEMBER_DEVICES: usize = 16;
pub const MAX_CARDS_IN: usize = 64;
const MAX_REMOVED: usize = 200;
const MAX_STATUS_PITS: usize = 64;
const MAX_STATUS_PREV: usize = 8;

fn valid_hex_len(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Ultimo istante plausibile in uno stato (anno 2100): oltre, o sotto zero, è un dato rotto.
const MAX_TIME: i64 = 4_102_444_800;

fn sanitize_status(s: &mut Status) {
    for t in [&mut s.at, &mut s.since, &mut s.pit_since, &mut s.chute_until, &mut s.short_until, &mut s.focus_until] {
        *t = (*t).clamp(0, MAX_TIME);
    }
    // il millesimo vale solo se è dentro il secondo di `at`
    if s.at_ms.div_euclid(1000) != s.at {
        s.at_ms = 0;
    }
    // numeri non finiti o enormi: NaN e infiniti renderebbero la classifica inservibile
    for p in &mut s.pts {
        *p = if p.is_finite() { p.clamp(-1e12, 1e12) } else { 0.0 };
    }
    if !s.mult.is_finite() || s.mult < 0.0 {
        s.mult = 0.0;
    }
    s.level = if s.level.is_finite() { s.level.clamp(0.0, 1.0) } else { 0.0 };
    s.plan = if s.plan.is_finite() { s.plan.clamp(0.0, 1.0) } else { 0.0 };
    if s.name.chars().count() > 60 {
        s.name = s.name.chars().take(60).collect();
    }
    if s.doing.chars().count() > 80 {
        s.doing = s.doing.chars().take(80).collect();
    }
    if s.prev.len() > MAX_STATUS_PREV {
        s.prev.truncate(MAX_STATUS_PREV);
    }
    if s.pits.len() > MAX_STATUS_PITS {
        s.pits.truncate(MAX_STATUS_PITS);
    }
    if !s.photo.is_empty() && !valid_hex_len(&s.photo, 16) {
        s.photo.clear();
    }
    if let Some(d) = &mut s.sday {
        d.sanitize();
    }
    if let Some(p) = &mut s.prof {
        p.reps_week = p.reps_week.min(1_000_000);
    }
    if let Some(h) = &mut s.hist {
        if h.secs.len() > HIST_DAYS {
            h.secs.truncate(HIST_DAYS);
        }
        if h.what.len() > WHAT_DAYS {
            h.what.truncate(WHAT_DAYS);
        }
        // punti e punti sotto zero: al più un valore per giorno, come i secondi
        h.pts.truncate(HIST_DAYS);
        for v in &mut h.pts {
            *v = (*v).min(100_000_000);
        }
        h.neg.truncate(HIST_DAYS);
        for day in &mut h.what {
            if day.len() > WHAT_TOP {
                day.truncate(WHAT_TOP);
            }
        }
    }
}

/// Divide le schede in gruppi che stanno in un messaggio (`max` byte di JSON ciascuno).
pub fn card_chunks(cards: Vec<Card>, max: usize) -> Vec<Vec<Card>> {
    let mut out: Vec<Vec<Card>> = Vec::new();
    let mut size = 0;
    for c in cards {
        let n = serde_json::to_string(&c).map(|j| j.len()).unwrap_or(0);
        if n > max {
            continue;
        }
        if out.is_empty() || size + n > max {
            out.push(Vec::new());
            size = 2;
        }
        size += n + 1;
        out.last_mut().expect("gruppo").push(c);
    }
    out
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Group {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub members: BTreeMap<String, Member>,
    /// amministratore (id utente di chi ha creato il gruppo); vuoto finché non si sa
    #[serde(default)]
    pub admin: String,
    /// chiave pubblica dell'amministratore del gruppo (BIP-340 hex)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub admin_pk: String,
    /// chiave privata dell'amministratore (solo su dispositivi dell'admin; sincronizzata via Sess::Sync)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub admin_sk: String,
    /// ultima firma valida delle impostazioni correnti (per poterle ripetere agli altri membri)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub admin_sig: String,
    /// utenti rimossi dall'amministratore
    #[serde(default)]
    pub removed: Vec<String>,
    /// foto del gruppo (hash)
    #[serde(default)]
    pub photo: String,
    /// quando l'amministratore ha cambiato le impostazioni l'ultima volta
    #[serde(default)]
    pub info_at: i64,
    /// circuito fissato dall'amministratore; `None` = uno diverso ogni giorno
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circuit: Option<u32>,
    /// istante dell'ultimo avviso già mostrato (per non ripeterli)
    #[serde(default)]
    pub ping_seen: i64,
    /// quando ci si è entrati da questo dispositivo; 0 = gruppo salvato da una versione
    /// precedente all'amministratore (vedi [`Group::legacy`])
    #[serde(default)]
    pub joined_at: i64,
    /// gruppo su approvazione: epoca annunciata dall'amministratore (0 = gruppo aperto)
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub info_epoch: u32,
    /// chiave del gruppo che si ha e la sua epoca (vuota = non ancora accettati)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub epoch: u32,
    /// chiave privata personale per questo gruppo (richieste firmate, chiave del gruppo
    /// cifrata per noi); uguale sui propri dispositivi
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub my_sk: String,
    /// solo amministratore: chiavi pubbliche dei membri accettati (chiave → utente)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub member_pks: BTreeMap<String, String>,
    /// solo amministratore: richieste di entrare in attesa e chiavi rifiutate
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requests: Vec<JoinRequest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
    /// consegne di chiavi firmate dell'epoca corrente: chi è membro le ripete a chi ha perso
    /// la sua (era offline quando i relay l'hanno scartata), anche se l'amministratore non c'è
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys_log: Vec<KeysLog>,
    /// epoca più alta vista in un messaggio sigillato (non autenticata: serve solo a chiedere
    /// di nuovo la chiave, mai a decidere se il gruppo è chiuso)
    #[serde(skip)]
    pub key_hint: u32,
    /// chiavi a cui si è appena ripetuta una consegna (per non farlo a ogni richiesta)
    #[serde(skip)]
    pub replayed: BTreeMap<String, i64>,
    /// richieste di entrare già servite (chiave → ora della richiesta): i relay ripropongono la
    /// stessa richiesta a ogni avvio per una settimana, e senza ricordarla la chiave si
    /// rimanderebbe ogni volta. Chi la perde davvero chiede di nuovo, con un'ora nuova.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub answered: BTreeMap<String, i64>,
    /// schede (gruppo su approvazione) di chi risultava tolto: se le impostazioni che lo
    /// riammettono arrivano dopo, valgono di nuovo
    #[serde(skip)]
    pub parked: Vec<Card>,
    /// solo amministratore: per ogni utente l'ultima decisione presa (tolto o riammesso) e
    /// quando, uguale sui suoi dispositivi. Le impostazioni firmate dicono solo chi è tolto
    /// adesso: senza i tempi un dispositivo rimasto indietro annullerebbe le rimozioni fatte
    /// da un altro
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roster: BTreeMap<String, Mark>,
    /// solo amministratore: la chiave va cambiata appena si è nella stanza (si è adottata
    /// quella di un altro proprio dispositivo con la stessa epoca, data forse a chi è tolto)
    #[serde(default, skip_serializing_if = "is_false")]
    pub rekey_due: bool,
    /// quando si è deciso il cambio di chiave in sospeso (0 = da prima di aprire l'app)
    #[serde(skip)]
    pub rekey_due_at: i64,
    /// chiavi personali a cui è stata data la chiave del gruppo che si ha (consegna completa
    /// adottata da un altro proprio dispositivo), per rivedere il cambio in sospeso
    #[serde(skip)]
    pub key_pks: Vec<String>,
    /// solo amministratore: chiavi personali di chi è stato tolto (chiave → utente), per
    /// accorgersi se una chiave del gruppo data da un altro proprio dispositivo è arrivata a loro
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub out_pks: BTreeMap<String, String>,
    /// solo amministratore: chiavi personali sconosciute trovate in una consegna di un altro
    /// proprio dispositivo, per cui si è già cambiata la chiave una volta (vedi `keys_in`)
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub doubt: BTreeSet<String>,
    /// ultimo tentativo di rimettere d'accordo le chiavi (sigillato della propria epoca che
    /// non si apre: vedi [`Reaction::Heal`])
    #[serde(skip)]
    pub heal_at: i64,
    /// dopo un sigillato della propria epoca che non si apre: chiedere di nuovo la chiave
    #[serde(skip)]
    pub heal_ask: bool,
    /// ultima consegna ripetuta a chi è rimasto con una chiave vecchia (vedi [`Group::catch_up`])
    #[serde(skip)]
    pub catch_at: i64,
    /// ultimi eventi del gruppo su questo dispositivo (chiavi, impostazioni, richieste), per
    /// la diagnostica: (quando, cosa, quante volte di fila). Solo sigle e conteggi
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<(i64, String, u32)>,
}

/// Decisione dell'amministratore su un utente (vedi [`Group::roster`]).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Mark {
    pub at: i64,
    /// `true` = tolto, `false` = riammesso
    pub out: bool,
}

/// Ogni quanto al più si prova a rimettere d'accordo le chiavi.
const HEAL_EVERY: i64 = 120;
/// Attesa prima di un cambio di chiave deciso da un messaggio (vedi [`Group::rekey_ready`]).
const REKEY_WAIT: i64 = 20;

/// Tra due chiavi diverse della stessa epoca vince sempre la stessa, ovunque: quella con
/// l'impronta più alta.
fn key_wins(new: &str, old: &str) -> bool {
    crate::p2p::sha256_hex(new.as_bytes()) > crate::p2p::sha256_hex(old.as_bytes())
}

/// Schede di chi risultava tolto tenute da parte (vedi [`Group::parked`]).
const MAX_PARKED: usize = 32;

/// Una consegna di chiavi firmata dall'amministratore (vedi [`GroupMsg::Keys`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct KeysLog {
    pub epoch: u32,
    pub at: i64,
    pub boxes: Vec<crate::gate::KeyBox>,
    pub sig: String,
}

/// Consegne ricordate per epoca (ognuna ha poche chiavi; il cambio di chiave le ha tutte).
const MAX_KEYS_LOG: usize = 16;
/// Eventi ricordati per la diagnostica (vedi [`Group::events`]).
const MAX_EVENTS: usize = 60;
/// Ogni quanto si ripete al più una consegna alla stessa chiave.
const REPLAY_EVERY: i64 = 300;
/// Richieste servite ricordate (vedi [`Group::answered`]).
const MAX_ANSWERED: usize = 256;

/// Cosa fare con un `Info` ricevuto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InfoResult {
    /// ignorato (non viene dall'amministratore o è vecchio)
    Ignored,
    Applied,
    /// l'utente è stato rimosso dal gruppo
    Removed,
}

/// Cosa deve fare l'app con un messaggio del gruppo ricevuto (vedi [`Groups::control_in`]).
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Reaction {
    None,
    /// impostazioni applicate (da ripetere agli altri); `gone` = nomi di chi è appena stato tolto
    Applied {
        gone: Vec<String>,
    },
    /// l'amministratore ci ha tolto: il gruppo è stato lasciato (`name` = suo nome)
    Removed {
        name: String,
    },
    /// amministratore: richiesta di entrare nuova (`name` = chi chiede)
    Request {
        name: String,
    },
    /// da mandare nella stanza (chiave del gruppo per chi la chiede)
    Send(GroupMsg),
    /// chiave del gruppo ricevuta (`first` = si era in attesa di entrare)
    Joined {
        first: bool,
    },
    /// la chiave è cambiata mentre si era via: richiederla
    AskKey,
    /// sigillato della propria epoca che non si apre: da mandare (non conservati) le consegne
    /// per rimettere d'accordo le chiavi, poi richiedere la chiave (vedi [`Group::heal`])
    Heal(Vec<GroupMsg>),
    /// messaggio sigillato aperto
    Open(Inner),
    /// messaggio in chiaro di un gruppo aperto (schede, foto, avvisi…)
    Plain(GroupMsg),
}

impl Group {
    /// Diagnostica: un evento del gruppo (sigle e conteggi, mai chiavi). Lo stesso evento di
    /// fila aumenta solo il conteggio.
    pub fn note(&mut self, now: i64, what: impl Into<String>) {
        let what = what.into();
        if let Some(last) = self.events.last_mut() {
            if last.1 == what {
                last.0 = now;
                last.2 = last.2.saturating_add(1);
                return;
            }
        }
        if self.events.len() >= MAX_EVENTS {
            self.events.remove(0);
        }
        self.events.push((now, what, 1));
    }

    /// Gruppo creato prima che esistesse l'amministratore: nessuno lo è, e chi lo rinomina per
    /// primo lo diventa. Non vale per chi entra adesso in un gruppo il cui amministratore non
    /// si è ancora fatto sentire.
    pub fn legacy(&self) -> bool {
        self.admin.is_empty() && self.joined_at == 0
    }

    /// Si può rinominare (e cambiare la foto): l'amministratore, o chiunque nei gruppi
    /// precedenti all'amministratore.
    pub fn can_admin(&self, me: &str) -> bool {
        (!self.admin.is_empty() && self.admin == me) || self.legacy()
    }

    pub fn ensure_admin_keys(&mut self) {
        if self.admin_sk.is_empty() {
            let (sk, pk) = new_admin_keypair();
            self.admin_sk = sk;
            self.admin_pk = pk;
        } else if self.admin_pk.is_empty() {
            if let Some(sk_bytes) = hex_dec::<32>(self.admin_sk.trim()) {
                if let Ok(sk) = k256::schnorr::SigningKey::from_bytes(&k256::FieldBytes::from(sk_bytes)) {
                    self.admin_pk = hex_enc(&sk.verifying_key().to_bytes());
                }
            }
        }
    }

    pub fn sign_current_info(&mut self) {
        self.ensure_admin_keys();
        // si firma il nome come lo salveranno gli altri, così chi lo ripete lo ripete uguale
        let name: String = self.name.trim().chars().take(60).collect();
        if !name.is_empty() {
            self.name = name;
        }
        if let Some(sig) = sign_info(
            &self.code,
            &self.admin,
            &self.name,
            &self.photo,
            &self.removed,
            self.info_at,
            self.circuit,
            self.info_epoch,
            &self.admin_sk,
        ) {
            self.admin_sig = sig;
        }
    }

    // ---------- ingresso su approvazione (vedi `crate::gate`) ----------

    /// Gruppo su approvazione (si entra solo se l'amministratore accetta).
    pub fn closed(&self) -> bool {
        self.info_epoch > 0 || self.epoch > 0
    }

    /// Serve la chiave del gruppo: non ancora accettati, o cambiata mentre si era via.
    pub fn needs_key(&self) -> bool {
        self.closed() && (self.key.is_empty() || self.epoch < self.info_epoch)
    }

    /// Chiave pubblica personale per il gruppo (creata la prima volta).
    pub fn my_pk(&mut self) -> String {
        if crate::gate::public_of(&self.my_sk).is_none() {
            self.my_sk = crate::gate::keypair().0;
        }
        crate::gate::public_of(&self.my_sk).unwrap_or_default()
    }

    /// Sigilla un messaggio per i membri; `None` senza chiave.
    pub fn seal(&self, inner: &Inner) -> Option<GroupMsg> {
        if self.key.is_empty() {
            return None;
        }
        let plain = serde_json::to_vec(inner).ok()?;
        let data = crate::gate::seal(&self.code, &self.key, self.epoch, &plain)?;
        Some(GroupMsg::Sealed { epoch: self.epoch, data, kid: crate::group_diag::key_tag(&self.key) })
    }

    /// Apre un messaggio sigillato della propria epoca.
    pub fn open(&self, epoch: u32, data: &str) -> Option<Inner> {
        if self.key.is_empty() || epoch != self.epoch {
            return None;
        }
        let plain = crate::gate::open(&self.code, &self.key, epoch, data)?;
        serde_json::from_slice(&plain).ok()
    }

    /// Richiesta di entrare (o di riavere la chiave), firmata con la chiave personale.
    pub fn join_req(&mut self, uid: &str, name: &str, photo: &str, now: i64) -> Option<GroupMsg> {
        self.my_pk();
        // un'epoca vista in un sigillato vale una richiesta sola (se è vera, i membri continuano
        // a mandare sigillati e la si rivede; se è falsa non fa chiedere all'infinito)
        if !self.key.is_empty() {
            self.key_hint = 0;
        }
        self.heal_ask = false;
        self.note(now, "chiesta la chiave all'amministratore");
        let name: String = name.trim().chars().take(40).collect();
        let (pk, sig) = crate::gate::sign_join(&self.my_sk, &self.code, uid, &name, photo, now)?;
        Some(GroupMsg::JoinReq { pk, uid: uid.to_string(), name, photo: photo.to_string(), at: now, sig })
    }

    /// Chiave del gruppo corrente per queste chiavi pubbliche, firmata (solo l'amministratore).
    fn keys_msg(&self, pks: &[String], now: i64) -> Option<GroupMsg> {
        if self.admin_sk.is_empty() || self.key.is_empty() {
            return None;
        }
        let boxes: Vec<crate::gate::KeyBox> =
            pks.iter().filter_map(|pk| crate::gate::key_box(&self.code, pk, self.epoch, &self.key)).collect();
        if boxes.is_empty() {
            return None;
        }
        let sig = crate::gate::sign_boxes(&self.admin_sk, &self.code, self.epoch, now, &boxes)?;
        Some(GroupMsg::Keys { epoch: self.epoch, at: now, boxes, sig })
    }

    /// La richiesta di `pk` fatta all'ora `at` è già stata servita (o ce n'è una più nuova)?
    fn answered_already(&self, pk: &str, at: i64) -> bool {
        self.answered.get(pk).is_some_and(|t| at <= *t)
    }

    /// Ricorda di aver servito la richiesta di `pk` fatta all'ora `at`.
    fn mark_answered(&mut self, pk: &str, at: i64, now: i64) {
        self.answered.retain(|_, t| *t >= now - REQUEST_TTL);
        while self.answered.len() >= MAX_ANSWERED {
            let Some(old) = self.answered.iter().min_by_key(|(_, t)| **t).map(|(k, _)| k.clone()) else { break };
            self.answered.remove(&old);
        }
        self.answered.insert(pk.to_string(), at);
    }

    /// L'amministratore chiude il gruppo (d'ora in poi si entra su approvazione) o, se è già
    /// chiuso, cambia la chiave: nuova epoca, chiave per i membri registrati (tranne `drop`).
    /// Restituisce il messaggio con le chiavi da mandare (dopo aver mandato le impostazioni).
    pub fn rekey(&mut self, me: &str, drop: &[String], now: i64) -> Option<GroupMsg> {
        if self.admin_sk.is_empty() {
            return None;
        }
        let my_pk = self.my_pk();
        // le rimozioni decise sugli altri propri dispositivi valgono anche qui
        self.reconcile_removed();
        self.drop_excluded_pks(drop);
        self.member_pks.insert(my_pk, me.to_string());
        self.rekey_due = false;
        self.key_pks = self.member_pks.keys().cloned().collect();
        self.key = crate::gate::new_group_key();
        self.epoch = self.epoch.max(self.info_epoch) + 1;
        self.info_epoch = self.epoch;
        self.info_at = self.info_at.max(now - 1) + 1;
        self.sign_current_info();
        let pks: Vec<String> = self.member_pks.keys().cloned().collect();
        let t = crate::group_diag::key_tag(&self.key);
        self.note(now, format!("chiave nuova creata: epoca {} · impronta {t} · per {} chiavi", self.epoch, pks.len()));
        self.keys_msg(&pks, now)
    }

    /// Amministratore: `uid` è tolto, per le impostazioni firmate o per una decisione presa su
    /// un altro proprio dispositivo (non deve avere la chiave).
    pub fn excluded(&self, uid: &str) -> bool {
        self.removed.iter().any(|r| r == uid) || self.roster.get(uid).is_some_and(|m| m.out)
    }

    /// Amministratore: impostazioni firmate da un altro proprio dispositivo (anche vecchie): chi
    /// elencano come tolto lo resta, salvo una riammissione decisa dopo. Una riammissione non
    /// si deduce mai dall'assenza dall'elenco (potrebbe solo non averlo saputo).
    pub fn note_removed(&mut self, removed: &[String], at: i64) {
        if self.admin_sk.is_empty() {
            return;
        }
        self.seed_roster();
        for u in removed.iter().take(MAX_REMOVED) {
            let newer = self.roster.get(u).is_none_or(|m| m.at < at);
            if newer {
                // tolto altrove ma qui aveva ancora la chiave: la si cambia
                if !self.excluded(u) && self.member_pks.values().any(|x| x == u) && self.closed() {
                    self.rekey_due = true;
                }
                self.mark(u, at, true);
            }
        }
    }

    /// Amministratore: le chiavi personali di chi è tolto lasciano i membri (le si ricorda a parte).
    fn drop_excluded_pks(&mut self, drop: &[String]) {
        let gone: Vec<(String, String)> = self
            .member_pks
            .iter()
            .filter(|(_, u)| drop.contains(u) || self.excluded(u))
            .map(|(k, u)| (k.clone(), u.clone()))
            .collect();
        for (k, u) in gone {
            self.member_pks.remove(&k);
            self.note_out_pk(&k, &u);
        }
    }

    fn note_out_pk(&mut self, pk: &str, uid: &str) {
        if self.admin_sk.is_empty() {
            return;
        }
        if self.out_pks.len() >= MAX_REMOVED && !self.out_pks.contains_key(pk) {
            if let Some(k) = self.out_pks.keys().next().cloned() {
                self.out_pks.remove(&k);
            }
        }
        self.out_pks.insert(pk.to_string(), uid.to_string());
    }

    /// Amministratore: le chiavi personali di chi è stato riammesso tornano tra i membri.
    fn restore_readmitted_pks(&mut self) {
        let back: Vec<(String, String)> =
            self.out_pks.iter().filter(|(_, u)| !self.excluded(u)).map(|(k, u)| (k.clone(), u.clone())).collect();
        for (k, u) in back {
            self.out_pks.remove(&k);
            self.member_pks.entry(k).or_insert(u);
        }
    }

    /// Amministratore: una chiave del gruppo arrivata (anche) a queste chiavi personali è
    /// arrivata a qualcuno che qui risulta tolto.
    fn reached_excluded<'a>(&self, pks: impl IntoIterator<Item = &'a String>) -> bool {
        pks.into_iter().any(|k| {
            self.out_pks.get(k).is_some_and(|u| self.excluded(u))
                || self.member_pks.get(k).is_some_and(|u| self.excluded(u))
        })
    }

    /// Amministratore: chi è tra i rimossi firmati e non ha ancora una decisione ricordata (tolto
    /// prima che esistessero, o le impostazioni sono appena arrivate) la riceve, con l'istante
    /// delle impostazioni: così impostazioni altrui più nuove non lo riammettono per sbaglio.
    fn seed_roster(&mut self) {
        if self.admin_sk.is_empty() {
            return;
        }
        let at = self.info_at;
        let missing: Vec<String> = self.removed.iter().filter(|u| !self.roster.contains_key(*u)).cloned().collect();
        for u in missing {
            self.mark(&u, at, true);
        }
    }

    /// Amministratore: c'è qualcuno tolto di cui non si conosce nessuna chiave personale (non
    /// si può riconoscere in una consegna).
    fn blind(&self) -> bool {
        self.removed
            .iter()
            .chain(self.roster.iter().filter(|(_, m)| m.out).map(|(u, _)| u))
            .any(|u| !self.out_pks.values().any(|x| x == u) && !self.member_pks.values().any(|x| x == u))
    }

    fn mark(&mut self, uid: &str, at: i64, out: bool) {
        if self.roster.len() >= MAX_REMOVED && !self.roster.contains_key(uid) {
            if let Some(old) = self.roster.iter().min_by_key(|(_, m)| m.at).map(|(u, _)| u.clone()) {
                self.roster.remove(&old);
            }
        }
        self.roster.insert(uid.to_string(), Mark { at, out });
    }

    /// Amministratore: l'elenco dei rimossi secondo le decisioni ricordate (chi vi è segnato
    /// tolto c'è, chi vi è segnato riammesso no; gli altri come nelle impostazioni). `true` se
    /// è cambiato (le impostazioni vanno firmate di nuovo).
    pub fn reconcile_removed(&mut self) -> bool {
        if self.admin_sk.is_empty() {
            return false;
        }
        self.seed_roster();
        let mut next: Vec<String> =
            self.removed.iter().filter(|u| self.roster.get(*u).is_none_or(|m| m.out)).cloned().collect();
        let mut add: Vec<(&String, &Mark)> = self.roster.iter().filter(|(u, m)| m.out && !next.contains(u)).collect();
        add.sort_by_key(|(_, m)| m.at);
        next.extend(add.into_iter().map(|(u, _)| u.clone()));
        while next.len() > MAX_REMOVED {
            next.remove(0);
        }
        if next == self.removed {
            return false;
        }
        for u in &next {
            self.members.remove(u);
        }
        self.removed = next;
        true
    }

    /// Richiesta di entrare ricevuta (conta solo per l'amministratore).
    #[allow(clippy::too_many_arguments)]
    pub fn request_in(
        &mut self,
        pk: &str,
        uid: &str,
        name: &str,
        photo: &str,
        at: i64,
        sig: &str,
        now: i64,
    ) -> RequestResult {
        if self.admin_sk.is_empty() || !self.closed() || self.key.is_empty() {
            return RequestResult::Ignored;
        }
        if at > now + MAX_INFO_SKEW || at < now - REQUEST_TTL || name.chars().count() > 40 || uid.len() > 64 {
            return RequestResult::Ignored;
        }
        if !crate::gate::verify_join(&self.code, pk, uid, name, photo, at, sig) {
            return RequestResult::Ignored;
        }
        // chiave di un membro già accettato (ha perso un cambio di chiave, o un suo dispositivo
        // nuovo): l'identità è la chiave, non l'utente dichiarato
        if let Some(member) = self.member_pks.get(pk) {
            if !self.excluded(member) {
                // la stessa richiesta riproposta dai relay: servita già
                if self.answered_already(pk, at) {
                    return RequestResult::Ignored;
                }
                let who = crate::group_diag::short(member);
                let Some(msg) = self.keys_msg(&[pk.to_string()], now) else { return RequestResult::Ignored };
                self.note(now, format!("chiave rimandata a {name} ({who}): è già membro"));
                self.mark_answered(pk, at, now);
                return RequestResult::Grant(msg);
            }
            // chiave di chi è stato tolto rimasta da un altro proprio dispositivo: non vale più,
            // la richiesta si decide di nuovo
            if let Some(u) = self.member_pks.remove(pk) {
                self.note_out_pk(pk, &u);
            }
        }
        if self.refused.iter().any(|r| r == pk) {
            return RequestResult::Ignored;
        }
        self.requests.retain(|r| now - r.at < REQUEST_TTL && !self.member_pks.contains_key(&r.pk));
        if let Some(r) = self.requests.iter_mut().find(|r| r.pk == pk) {
            if at > r.at {
                r.at = at;
                r.name = name.to_string();
                r.photo = photo.to_string();
                r.uid = uid.to_string();
            }
            return RequestResult::Pending(false);
        }
        // chi è stato tolto: una sola richiesta, la più recente (rientrando con l'invito ha una
        // chiave nuova; quella di prima può aver chiesto un attimo prima di sapere di essere
        // stato tolto). Si sostituisce in silenzio, tenendo da quando aspetta. Per gli altri
        // ogni chiave resta una riga a sé (l'utente è dichiarato, non verificato).
        if self.excluded(uid) {
            if let Some(r) = self.requests.iter_mut().find(|r| r.uid == uid) {
                if at > r.at {
                    r.pk = pk.to_string();
                    r.at = at;
                    r.name = name.to_string();
                    r.photo = photo.to_string();
                }
                return RequestResult::Pending(false);
            }
        }
        if self.requests.len() >= MAX_REQUESTS {
            self.requests.sort_by_key(|r| r.at);
            self.requests.remove(0);
        }
        let since = at.min(now);
        self.requests.push(JoinRequest {
            pk: pk.to_string(),
            uid: uid.to_string(),
            name: name.to_string(),
            photo: photo.to_string(),
            since,
            at: since,
        });
        self.note(now, format!("richiesta di entrare da {name} ({})", crate::group_diag::short(uid)));
        RequestResult::Pending(true)
    }

    /// L'amministratore accetta una richiesta: la chiave del gruppo per quella chiave.
    pub fn accept(&mut self, pk: &str, now: i64) -> Option<GroupMsg> {
        let i = self.requests.iter().position(|r| r.pk == pk)?;
        let r = self.requests.remove(i);
        let back = self.excluded(&r.uid);
        // chi era stato tolto e viene riaccettato non è più tra i rimossi (cambia l'Info)
        if self.removed.contains(&r.uid) {
            self.removed.retain(|x| *x != r.uid);
            self.info_at = self.info_at.max(now - 1) + 1;
            self.sign_current_info();
        }
        // riammesso: lo sanno anche gli altri propri dispositivi
        if back {
            self.mark(&r.uid, self.info_at.max(now), false);
        }
        self.out_pks.retain(|_, u| *u != r.uid);
        self.member_pks.insert(r.pk.clone(), r.uid.clone());
        self.refused.retain(|x| *x != r.pk);
        self.note(now, format!("accettato {} ({})", r.name, crate::group_diag::short(&r.uid)));
        self.keys_msg(&[r.pk], now)
    }

    /// L'amministratore rifiuta: la richiesta sparisce e quella chiave non viene più mostrata.
    pub fn refuse(&mut self, pk: &str) {
        self.requests.retain(|r| r.pk != pk);
        if !self.refused.iter().any(|r| r == pk) {
            self.refused.push(pk.to_string());
        }
        if self.refused.len() > 200 {
            self.refused.remove(0);
        }
    }

    /// Chiavi ricevute: se c'è quella per noi, firmata dall'amministratore e di un'epoca
    /// nuova, la si prende. Con la stessa epoca ma una chiave diversa (due dispositivi
    /// dell'amministratore l'hanno cambiata ognuno per conto suo) si tiene quella che vince
    /// ovunque (vedi [`key_wins`]). `true` se ora si ha una chiave diversa.
    pub fn keys_in(&mut self, epoch: u32, at: i64, boxes: &[crate::gate::KeyBox], sig: &str, now: i64) -> bool {
        if self.admin_pk.is_empty() || epoch == 0 || at > now + MAX_INFO_SKEW || epoch < self.epoch {
            return false;
        }
        // la firma si verifica sempre: le caselle arrivano con il messaggio, non dal registro
        if !crate::gate::verify_boxes(&self.admin_pk, &self.code, epoch, at, boxes, sig) {
            self.note(now, format!("consegna di chiave epoca {epoch} con firma non valida: scartata"));
            return false;
        }
        let me = self.my_pk();
        let mine =
            boxes.iter().find(|b| b.to == me).and_then(|b| crate::gate::open_box(&self.code, &self.my_sk, epoch, b));
        let same = epoch == self.epoch && !self.key.is_empty();
        // consegna perdente della stessa epoca: non la si tiene (né la si ripete ad altri)
        if same && mine.as_ref().is_some_and(|k| *k != self.key && !key_wins(k, &self.key)) {
            let (t, m) = (
                mine.as_deref().map(crate::group_diag::key_tag).unwrap_or_default(),
                crate::group_diag::key_tag(&self.key),
            );
            self.note(
                now,
                format!("consegna di chiave epoca {epoch} · impronta {t} scartata: stessa epoca, vince la mia {m}"),
            );
            return false;
        }
        let known = self.keys_log.iter().any(|k| k.epoch == epoch && k.at == at && k.sig == sig);
        if !known {
            self.keys_log.retain(|k| k.epoch >= epoch);
            if self.keys_log.len() >= MAX_KEYS_LOG {
                self.keys_log.remove(0);
            }
            self.keys_log.push(KeysLog { epoch, at, boxes: boxes.to_vec(), sig: sig.to_string() });
        }
        let Some(key) = mine else {
            if epoch > self.epoch {
                self.note(
                    now,
                    format!(
                        "consegna di chiave epoca {epoch} (la mia è {}) per {} chiavi, nessuna per me",
                        self.epoch,
                        boxes.len()
                    ),
                );
            }
            return false;
        };
        if same {
            if key == self.key {
                return false;
            }
            // le consegne della chiave perdente non si ripetono più
            let (code, sk) = (self.code.clone(), self.my_sk.clone());
            self.keys_log.retain(|k| {
                k.epoch != epoch
                    || k.boxes
                        .iter()
                        .find(|b| b.to == me)
                        .is_none_or(|b| crate::gate::open_box(&code, &sk, epoch, b).as_deref() == Some(key.as_str()))
            });
        }
        // dispositivo dell'amministratore: la consegna con la propria casella è quella completa
        // (cambio di chiave di un altro proprio dispositivo). Se è arrivata anche a chi qui
        // risulta tolto la si cambia; altrimenti la chiave di prima, ora superata, non conta più
        if !self.admin_sk.is_empty() && self.closed() {
            // chiavi che qui non si sanno attribuire: se c'è qualcuno tolto di cui non si
            // conosce la chiave potrebbe essere una di queste; si cambia la chiave una volta
            // per ognuna (poi la si lascia: un altro proprio dispositivo l'ha data a chi conosce)
            let unknown: Vec<String> = boxes
                .iter()
                .map(|b| b.to.clone())
                .filter(|k| {
                    *k != me
                        && !self.member_pks.contains_key(k)
                        && !self.out_pks.contains_key(k)
                        && !self.doubt.contains(k)
                })
                .collect();
            let blind = !unknown.is_empty() && self.blind();
            if boxes.len() > 1 {
                self.key_pks = boxes.iter().map(|b| b.to.clone()).collect();
            }
            if self.reached_excluded(boxes.iter().map(|b| &b.to)) || blind {
                if !self.rekey_due {
                    self.rekey_due_at = now;
                    self.note(
                        now,
                        if blind {
                            "cambio di chiave da fare: consegna con chiavi sconosciute mentre c'è un tolto senza chiave nota"
                        } else {
                            "cambio di chiave da fare: la consegna è arrivata anche a chi è tolto"
                        },
                    );
                }
                self.rekey_due = true;
                if blind {
                    if self.doubt.len() + unknown.len() > MAX_REMOVED {
                        self.doubt.clear();
                    }
                    self.doubt.extend(unknown);
                }
            } else if boxes.len() > 1 {
                // si vedono tutti quelli che hanno la chiave nuova: quella di prima non conta più
                self.rekey_due = false;
            }
        }
        let (t, old) = (crate::group_diag::key_tag(&key), crate::group_diag::key_tag(&self.key));
        let was = if same { format!(" · sostituisce l'impronta {old} della stessa epoca") } else { String::new() };
        self.note(
            now,
            format!("chiave ricevuta: epoca {epoch} · impronta {t} · consegna per {} chiavi{was}", boxes.len()),
        );
        self.key = key;
        self.epoch = epoch;
        self.info_epoch = self.info_epoch.max(epoch);
        self.keys_log.retain(|k| k.epoch >= epoch);
        true
    }

    /// Sigillato della propria epoca che non si apre: qualcuno ha un'altra chiave con lo
    /// stesso numero. Il messaggio non è autenticato, quindi non cambia niente: si ripete
    /// soltanto la propria consegna (l'amministratore la rifà per tutti i membri) e si chiede
    /// di nuovo la chiave, al più ogni [`HEAL_EVERY`]. Chi ha la chiave che vince la tiene,
    /// l'altro la adotta (vedi [`Group::keys_in`]).
    pub fn heal(&mut self, now: i64) -> Option<Vec<GroupMsg>> {
        if !self.closed() || self.key.is_empty() || now - self.heal_at < HEAL_EVERY {
            return None;
        }
        self.heal_at = now;
        if !self.admin_sk.is_empty() {
            let pks: Vec<String> = self.member_pks.keys().cloned().collect();
            self.note(
                now,
                format!("sigillato della mia epoca che non si apre: ripetuta la consegna a {} chiavi", pks.len()),
            );
            return Some(self.keys_msg(&pks, now).into_iter().collect());
        }
        self.heal_ask = true;
        self.note(now, "sigillato della mia epoca che non si apre: richiedo la chiave");
        Some(self.full_delivery().into_iter().collect())
    }

    /// Membro: la consegna firmata dell'epoca corrente con più caselle (il cambio di chiave,
    /// che ha anche quella dei dispositivi dell'amministratore) da cui si è avuta la propria.
    fn full_delivery(&self) -> Option<GroupMsg> {
        let me = crate::gate::public_of(&self.my_sk)?;
        let (code, sk, key, epoch) = (&self.code, &self.my_sk, &self.key, self.epoch);
        self.keys_log
            .iter()
            .filter(|k| {
                k.epoch == epoch
                    && k.boxes
                        .iter()
                        .find(|b| b.to == me)
                        .is_some_and(|b| crate::gate::open_box(code, sk, epoch, b).as_deref() == Some(key.as_str()))
            })
            .max_by_key(|k| k.boxes.len())
            .map(|k| GroupMsg::Keys { epoch: k.epoch, at: k.at, boxes: k.boxes.clone(), sig: k.sig.clone() })
    }

    /// Qualcuno manda dal vivo sigillati di un'epoca più vecchia della propria: non ha la
    /// chiave nuova (era via quando è cambiata e i relay non conservano più la consegna, o ha
    /// una versione che non la chiede). Gli si ripete la consegna completa dell'epoca
    /// corrente: firmata dall'amministratore e cifrata per ogni chiave personale, la apre solo
    /// chi c'è (mai chi è stato tolto), quindi la può passare chiunque l'abbia, anche senza
    /// l'amministratore. Al più ogni [`HEAL_EVERY`].
    pub fn catch_up(&mut self, now: i64) -> Option<GroupMsg> {
        if !self.closed() || self.key.is_empty() || now - self.catch_at < HEAL_EVERY {
            return None;
        }
        let msg = if self.admin_sk.is_empty() {
            self.full_delivery()?
        } else {
            let pks: Vec<String> = self.member_pks.keys().cloned().collect();
            self.keys_msg(&pks, now)?
        };
        self.catch_at = now;
        if let GroupMsg::Keys { epoch, boxes, .. } = &msg {
            let (e, n) = (*epoch, boxes.len());
            self.note(
                now,
                format!("qualcuno ha ancora una chiave vecchia: ripetuta la consegna dell'epoca {e} ({n} caselle)"),
            );
        }
        Some(msg)
    }

    /// Membro: a chi chiede di entrare con una chiave a cui l'amministratore ha già dato la
    /// chiave del gruppo di quest'epoca, si ripete quella consegna (firmata da lui, cifrata per
    /// quella chiave: non si può falsificare né serve ad altri).
    #[allow(clippy::too_many_arguments)]
    pub fn keys_replay(
        &mut self,
        pk: &str,
        uid: &str,
        name: &str,
        photo: &str,
        at: i64,
        sig: &str,
        now: i64,
    ) -> Option<GroupMsg> {
        if self.key.is_empty() || at > now + MAX_INFO_SKEW || at < now - REQUEST_TTL {
            return None;
        }
        if self.replayed.get(pk).is_some_and(|t| now - t < REPLAY_EVERY) || self.answered_already(pk, at) {
            return None;
        }
        let k = self.keys_log.iter().rev().find(|k| k.epoch == self.epoch && k.boxes.iter().any(|b| b.to == pk))?;
        if !crate::gate::verify_join(&self.code, pk, uid, name, photo, at, sig) {
            return None;
        }
        let msg = GroupMsg::Keys { epoch: k.epoch, at: k.at, boxes: k.boxes.clone(), sig: k.sig.clone() };
        if self.replayed.len() > 64 {
            self.replayed.clear();
        }
        self.replayed.insert(pk.to_string(), now);
        self.mark_answered(pk, at, now);
        Some(msg)
    }

    /// Gruppo ancora aperto: l'amministratore registra la chiave personale di chi manda lo
    /// stato, per dargli la chiave quando chiude il gruppo.
    pub fn note_member_key(&mut self, uid: &str, gpk: &str) {
        if self.closed() || self.admin_sk.is_empty() || gpk.is_empty() || uid.is_empty() {
            return;
        }
        if crate::gate::public_of(&self.my_sk).as_deref() == Some(gpk) {
            return;
        }
        if self.excluded(uid) || gpk.len() != 64 {
            return;
        }
        if self.member_pks.contains_key(gpk) {
            return;
        }
        // una chiave per dispositivo (le più vecchie lasciano il posto alle nuove)
        let mine: Vec<String> = self.member_pks.iter().filter(|(_, u)| *u == uid).map(|(k, _)| k.clone()).collect();
        if mine.len() >= MAX_MEMBER_DEVICES {
            self.member_pks.remove(&mine[0]);
        }
        self.member_pks.insert(gpk.to_string(), uid.to_string());
    }

    /// Stato o scheda da scartare perché di chi è stato tolto. Nei gruppi su approvazione conta
    /// solo l'utente (chi è fuori non ha la chiave): gli id dei dispositivi rimasti nell'elenco
    /// da rimozioni precedenti non bloccano chi è stato riammesso.
    pub fn blocked(&self, uid: &str, dev: &str, prev: &[String]) -> bool {
        if self.removed.iter().any(|r| r == uid) {
            return true;
        }
        !self.closed() && self.removed.iter().any(|r| r == dev || prev.contains(r))
    }

    /// Rimuove membri inattivi da più di `CARDS_DAYS` giorni (tranne l'amministratore).
    pub fn prune_stale(&mut self, now: i64) {
        if now <= 0 {
            return;
        }
        let cutoff = now - CARDS_DAYS * 86400;
        let admin = self.admin.clone();
        self.members.retain(|uid, m| uid == &admin || m.last_seen >= cutoff);
    }

    /// Sposta solo i dispositivi del membro sotto `new` in seguito a `status.prev`, senza mai
    /// toccare privilegi amministrativi o lista rimossi nei gruppi firmati/nuovi, e solo se
    /// `dev` apparteneva già alla voce `old` (o `old == dev`), impedendo il furto di punti altrui.
    fn merge_peer_member(&mut self, old: &str, new: &str, dev: &str) {
        if self.removed.contains(&old.to_string()) {
            return;
        }
        let owns_old = old == dev || self.members.get(old).is_some_and(|m| m.devices.contains_key(dev));
        if old == self.admin {
            // gruppo firmato o nuovo: l'amministratore è la sua chiave e cambia id solo con
            // impostazioni firmate; gruppo legacy pre-firme: come nelle versioni precedenti
            if !self.admin_pk.is_empty() || self.joined_at != 0 {
                return;
            }
            self.admin = new.to_string();
        }
        if !owns_old {
            return;
        }
        if let Some(m) = self.members.remove(old) {
            let e = self.members.entry(new.to_string()).or_default();
            for (d, s) in m.devices {
                if e.devices.len() >= MAX_MEMBER_DEVICES && !e.devices.contains_key(&d) {
                    continue;
                }
                e.devices.entry(d).or_insert(s);
            }
            if m.last_seen > e.last_seen {
                e.status = m.status;
                e.last_seen = m.last_seen;
            }
        }
    }

    /// Stato (o membro) di un utente, che arrivi da un dispositivo nuovo o già noto. Le voci
    /// salvate con l'id del dispositivo (versioni precedenti) passano sotto l'id utente.
    pub fn status_in(&mut self, dev: &str, status: Status, now: i64) {
        self.status_in_ms(dev, status, now.saturating_mul(1000));
    }

    /// Come [`Group::status_in`], con il nostro adesso al millesimo (per lo scarto degli orologi).
    pub fn status_in_ms(&mut self, dev: &str, mut status: Status, now_ms: i64) {
        let now = now_ms.div_euclid(1000);
        if dev.is_empty() || dev.len() > 64 || status.uid.len() > 64 {
            return;
        }
        if now > 0 && status.at > now + MAX_INFO_SKEW {
            return;
        }
        sanitize_status(&mut status);
        let uid = if status.uid.is_empty() { dev.to_string() } else { status.uid.clone() };
        // id precedenti dello stesso utente (e il dispositivo, per le versioni vecchie)
        let mut olds: Vec<String> = status.prev.clone();
        olds.push(dev.to_string());
        if self.blocked(&uid, dev, &status.prev) {
            // `removed` resta quello firmato dall'amministratore (si ripete agli altri così com'è)
            self.members.remove(&uid);
            return;
        }
        for old in olds.iter().filter(|o| **o != uid) {
            self.merge_peer_member(old, &uid, dev);
        }
        if !self.members.contains_key(&uid) {
            if self.members.len() >= MAX_GROUP_MEMBERS {
                self.prune_stale(now);
            }
            if self.members.len() >= MAX_GROUP_MEMBERS {
                return;
            }
        }
        // uno stato più vecchio di quello già noto (arrivato in ritardo per un'altra strada)
        // non deve annullare quello nuovo; uno stato dal vivo prevale sempre su una scheda ripetuta
        if let Some(m) = self.members.get(&uid) {
            if !m.devices.contains_key(dev) && m.devices.len() >= MAX_MEMBER_DEVICES {
                return;
            }
            if let Some(d) = m.devices.get(dev) {
                if !d.from_card && status.at < d.status.at {
                    return;
                }
            }
        }
        self.members.entry(uid).or_default().update_ms(dev, status, now_ms);
    }

    /// Schede da ripetere agli altri: i dispositivi dei membri che ora non sono collegati (chi
    /// è collegato manda da sé il proprio stato), dal più recente, tranne `skip`.
    pub fn cards(&self, now: i64, skip: &str) -> Vec<Card> {
        self.cards_quiet(now, skip, ONLINE_SECS)
    }

    /// Schede per chi è appena arrivato (entrato, riammesso): di tutti i membri, anche di chi
    /// si è fatto sentire da poco. Chi è ancora collegato le sostituisce col proprio stato;
    /// chi ha appena chiuso l'app (o l'ha sospesa) non lo farebbe. Una scheda non fa mai
    /// sembrare collegato nessuno.
    pub fn cards_all(&self, now: i64, skip: &str) -> Vec<Card> {
        self.cards_quiet(now, skip, 0)
    }

    fn cards_quiet(&self, now: i64, skip: &str, quiet: i64) -> Vec<Card> {
        let mut v: Vec<Card> = self
            .members
            .iter()
            .filter(|(uid, _)| !self.removed.contains(uid))
            .flat_map(|(_, m)| m.devices.iter())
            .filter(|(dev, d)| {
                dev.as_str() != skip && now - d.last_seen >= quiet && now - d.last_seen < CARDS_DAYS * 86400
            })
            .map(|(dev, d)| Card { dev: dev.clone(), seen: d.last_seen, status: d.status.clone() })
            .collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.seen));
        v.truncate(CARDS_MAX);
        v
    }

    /// Applica una scheda ripetuta da un altro (o conservata sui relay): vale solo se più
    /// recente di quanto già si sa di quel dispositivo, e non lo fa mai sembrare collegato
    /// (conta fino a quando si è fatto sentire). `true` se ha cambiato qualcosa.
    pub fn card_in(&mut self, card: Card, now: i64) -> bool {
        self.card_in_from(card, now, false)
    }

    /// Come [`Group::card_in`]; `first_hand` se la scheda arriva dal dispositivo stesso (la sua
    /// scheda conservata) e non da una copia di un altro membro.
    ///
    /// Priorità tra le schede di uno stesso dispositivo (la stessa persona ne ha una per
    /// dispositivo: le schede di dispositivi diversi non si escludono, si sommano in
    /// [`combine`]):
    /// 1. lo stato dal vivo del dispositivo ([`Member::update`]) vince sempre;
    /// 2. tra le schede (la sua conservata, quelle ripetute, le istantanee del gruppo lasciate
    ///    da altri membri) vale la più recente (`status.at`);
    /// 3. a parità di istante, la sua scheda vince sulle copie degli altri, mai su uno stato dal
    ///    vivo;
    /// 4. mappa di calore e profilo, che non viaggiano in ogni stato, si prendono anche da una
    ///    copia più vecchia se a quella tenuta mancano;
    /// 5. «visto l'ultima volta» avanza solo con una scheda che vince (una copia vecchia non
    ///    allunga il tempo contato a chi non si fa più sentire);
    /// 6. un dispositivo sta sotto una sola persona: se compare con due id (prima e dopo
    ///    l'allineamento ai propri dispositivi) vale quello della scheda più recente, e la voce
    ///    rimasta senza dispositivi sparisce.
    pub fn card_in_from(&mut self, card: Card, now: i64, first_hand: bool) -> bool {
        let Card { dev, seen, mut status } = card;
        let uid = if status.uid.is_empty() { dev.clone() } else { status.uid.clone() };
        if dev.is_empty() || uid.is_empty() || dev.len() > 64 || uid.len() > 64 {
            return false;
        }
        if self.blocked(&uid, &dev, &status.prev) {
            if self.closed() {
                self.parked.retain(|c| c.dev != dev);
                if self.parked.len() >= MAX_PARKED {
                    self.parked.remove(0);
                }
                self.parked.push(Card { dev, seen, status });
            }
            return false;
        }
        if now > 0 && status.at > now + MAX_INFO_SKEW {
            return false;
        }
        let seen = seen.min(now - ONLINE_SECS);
        if now > 0 && now - seen > CARDS_DAYS * 86400 {
            return false;
        }
        sanitize_status(&mut status);
        // un dispositivo è di una sola persona: la sua scheda più recente dice di chi. Una copia
        // vecchia con l'id di prima (scheda lasciata prima di allinearsi agli altri propri
        // dispositivi) non crea un doppione; una più recente sposta il dispositivo
        let elsewhere: Vec<(String, i64)> = self
            .members
            .iter()
            .filter(|(u, _)| **u != uid)
            .filter_map(|(u, m)| m.devices.get(&dev).map(|d| (u.clone(), d.status.at)))
            .collect();
        if elsewhere.iter().any(|(_, at)| *at >= status.at) {
            return false;
        }
        let olds: Vec<String> = status.prev.iter().cloned().chain(std::iter::once(dev.clone())).collect();
        for old in olds.iter().filter(|o| **o != uid) {
            self.merge_peer_member(old, &uid, &dev);
        }
        for (u, _) in elsewhere {
            if let Some(m) = self.members.get_mut(&u) {
                m.devices.remove(&dev);
                if m.devices.is_empty() && u != self.admin {
                    self.members.remove(&u);
                }
            }
        }
        if !self.members.contains_key(&uid) {
            if self.members.len() >= MAX_GROUP_MEMBERS {
                self.prune_stale(now);
            }
            if self.members.len() >= MAX_GROUP_MEMBERS {
                return false;
            }
        }
        let m = self.members.entry(uid).or_default();
        if !m.devices.contains_key(&dev) && m.devices.len() >= MAX_MEMBER_DEVICES {
            return false;
        }
        if let Some(d) = m.devices.get_mut(&dev) {
            let wins = status.at > d.status.at || (status.at == d.status.at && first_hand && d.from_card);
            if !wins {
                // una copia più vecchia (o uguale) non sostituisce: completa solo quello che manca
                let mut changed = false;
                if d.status.hist.is_none() && status.hist.is_some() {
                    d.status.hist = status.hist.take();
                    changed = true;
                }
                if d.status.sday.is_none() && status.sday.is_some() {
                    d.status.sday = status.sday.take();
                    changed = true;
                }
                if d.status.prof.is_none() && status.prof.is_some() {
                    d.status.prof = status.prof.take();
                    changed = true;
                }
                return changed;
            }
        }
        let old = m.devices.get(&dev);
        if status.sday.is_none() {
            status.sday = old.and_then(|d| d.status.sday.clone());
        }
        if status.hist.is_none() {
            status.hist = old.and_then(|d| d.status.hist.clone());
        }
        if status.prof.is_none() {
            status.prof = old.and_then(|d| d.status.prof.clone());
        }
        let last_seen = old.map_or(seen, |d| d.last_seen.max(seen));
        if status.at >= m.status.at || m.devices.is_empty() {
            m.status = status.clone();
        }
        m.last_seen = m.last_seen.max(last_seen);
        let (skew, skew_ms) = old.map_or((0, 0), |d| (d.skew, d.skew_ms));
        m.devices.insert(dev, DevStatus { status, last_seen, from_card: true, skew, skew_ms });
        true
    }

    /// Sposta un utente sotto un nuovo identificativo: voce del membro, amministratore e
    /// rimossi.
    pub fn rename_user(&mut self, old: &str, new: &str) {
        if let Some(m) = self.members.remove(old) {
            let e = self.members.entry(new.to_string()).or_default();
            for (d, s) in m.devices {
                e.devices.entry(d).or_insert(s);
            }
            if m.last_seen > e.last_seen {
                e.status = m.status;
                e.last_seen = m.last_seen;
            }
        }
        if self.admin == old {
            self.admin = new.to_string();
        }
        for r in self.removed.iter_mut() {
            if r == old {
                *r = new.to_string();
            }
        }
    }

    /// Applica le impostazioni dell'amministratore autenticate dalla sua firma Schnorr.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_info(
        &mut self,
        me: &str,
        admin: &str,
        name: &str,
        photo: &str,
        removed: &[String],
        at: i64,
        pk: &str,
        sig: &str,
        circuit: Option<u32>,
        epoch: u32,
        now: i64,
    ) -> InfoResult {
        // impostazioni senza firma (versioni precedenti, compresa la privata): valgono solo nei
        // gruppi nati prima delle firme (`joined_at == 0`) e solo per chi è l'amministratore,
        // nome e foto, come allora; mai su gruppi appena entrati né per togliere membri
        if pk.is_empty() && sig.is_empty() {
            if self.joined_at != 0
                || admin.is_empty()
                || self.closed()
                || !self.admin_pk.is_empty()
                || at <= self.info_at
                || at > now + MAX_INFO_SKEW
            {
                return InfoResult::Ignored;
            }
            if !self.admin.is_empty() && self.admin != admin {
                return InfoResult::Ignored;
            }
            self.admin = admin.to_string();
            if !name.trim().is_empty() {
                self.name = name.trim().chars().take(60).collect();
            }
            self.photo = if valid_hex_len(photo, 16) { photo.to_string() } else { String::new() };
            self.info_at = at;
            return InfoResult::Applied;
        }
        if admin.is_empty()
            || pk.is_empty()
            || sig.is_empty()
            || removed.len() > MAX_REMOVED
            || at <= 0
            || at <= self.info_at
            || at > now + MAX_INFO_SKEW
        {
            return InfoResult::Ignored;
        }
        // un gruppo su approvazione non torna aperto
        if self.closed() && epoch < self.info_epoch.max(1) {
            return InfoResult::Ignored;
        }
        if !verify_info_sig(&self.code, admin, name, photo, removed, at, circuit, epoch, pk, sig) {
            return InfoResult::Ignored;
        }
        if !self.admin_pk.is_empty() {
            if self.admin_pk != pk {
                return InfoResult::Ignored;
            }
        } else if !self.admin.is_empty() && (self.joined_at != 0 || self.admin != admin) {
            return InfoResult::Ignored;
        }
        // tolto da queste impostazioni? Membro con la chiave: solo se cambiano chiave (togliere
        // qualcuno la cambia sempre), così una rimozione vecchia ripetuta dopo la riammissione
        // non vale. Chi è in attesa (o rientrato con l'invito) resta e chiede.
        let listed = removed.iter().any(|r| r == me);
        let removes_me = listed
            && if !self.key.is_empty() {
                epoch > self.epoch
            } else {
                // senza chiave: solo da membro di un gruppo ancora aperto qui, con una rimozione
                // decisa ben dopo l'ingresso da qui (oltre lo scarto d'orologio ammesso). Chi
                // rientra con l'invito resta in attesa e chiede; nel dubbio si resta in attesa,
                // che non dà accesso a niente (senza chiave non si legge)
                !self.closed() && at > self.joined_at.saturating_add(MAX_INFO_SKEW)
            };
        self.admin = admin.to_string();
        self.admin_pk = pk.to_string();
        self.admin_sig = sig.to_string();
        if !name.trim().is_empty() {
            self.name = name.trim().chars().take(60).collect();
        }
        self.photo = if valid_hex_len(photo, 16) { photo.to_string() } else { String::new() };
        self.removed = removed.to_vec();
        self.circuit = circuit;
        self.info_at = at;
        self.info_epoch = self.info_epoch.max(epoch);
        let closed = self.closed();
        for r in removed {
            self.members.remove(r);
            if closed {
                continue;
            }
            self.members.retain(|_, m| {
                let had = !m.devices.is_empty();
                m.devices.remove(r);
                !had || !m.devices.is_empty()
            });
        }
        // schede di chi ora non è più tra i rimossi (arrivate prima di queste impostazioni)
        if !self.parked.is_empty() {
            for c in std::mem::take(&mut self.parked) {
                self.card_in(c, now);
            }
        }
        if removes_me {
            InfoResult::Removed
        } else {
            InfoResult::Applied
        }
    }

    /// Le impostazioni firmate da mandare (o ripetere) agli altri; `None` se non firmate.
    pub fn info_msg(&self) -> Option<GroupMsg> {
        if self.admin.is_empty() || self.admin_pk.is_empty() || self.admin_sig.is_empty() || self.info_at <= 0 {
            return None;
        }
        Some(GroupMsg::Info {
            admin: self.admin.clone(),
            name: self.name.clone(),
            photo: self.photo.clone(),
            removed: self.removed.clone(),
            at: self.info_at,
            pk: self.admin_pk.clone(),
            sig: self.admin_sig.clone(),
            circuit: self.circuit,
            epoch: self.info_epoch,
            log: self.roster_log().map(Box::new),
        })
    }

    /// Registro firmato delle decisioni, da mandare con le impostazioni (solo amministratore).
    fn roster_log(&self) -> Option<RosterLog> {
        if self.admin_sk.is_empty() || self.roster.is_empty() {
            return None;
        }
        let sig = sign_roster(&self.code, self.info_at, &self.roster, &self.admin_sk)?;
        Some(RosterLog { marks: self.roster.clone(), sig })
    }

    /// Unisce le decisioni di un altro proprio dispositivo: per ognuno la più recente (a pari
    /// istante vince la rimozione). `true` se qualcosa è cambiato.
    fn merge_roster(&mut self, marks: &BTreeMap<String, Mark>, cap: impl Fn(i64) -> i64) -> bool {
        let mut changed = false;
        for (u, m) in marks.iter().take(MAX_REMOVED) {
            let m = Mark { at: cap(m.at), out: m.out };
            let take = self.roster.get(u).is_none_or(|x| m.at > x.at || (m.at == x.at && m.out && !x.out));
            if take && u.len() <= 64 {
                self.mark(u, m.at, m.out);
                changed = true;
            }
        }
        changed
    }

    /// Amministratore: c'è un cambio di chiave in sospeso da fare adesso. Si aspetta un poco
    /// dopo averlo deciso, perché le impostazioni (con le decisioni) che accompagnano la chiave
    /// adottata possono arrivare subito dopo e renderlo inutile.
    pub fn rekey_ready(&self, now: i64) -> bool {
        self.rekey_due && !self.admin_sk.is_empty() && self.closed() && now - self.rekey_due_at >= REKEY_WAIT
    }

    /// Amministratore: la chiave che si ha (consegna `pks`) è arrivata a chi qui risulta tolto,
    /// o forse sì (chiavi sconosciute mentre c'è un tolto di cui non si conosce la chiave).
    fn leaked_to(&self, pks: &[String]) -> bool {
        let me = crate::gate::public_of(&self.my_sk).unwrap_or_default();
        self.reached_excluded(pks.iter())
            || (self.blind()
                && pks.iter().any(|k| *k != me && !self.member_pks.contains_key(k) && !self.out_pks.contains_key(k)))
    }

    /// «Ripara il gruppo», anteprima: chi rientrerebbe (utenti) e quante chiavi personali
    /// riceverebbero subito la chiave nuova.
    pub fn repair_preview(&self) -> (Vec<String>, usize) {
        let mut back: Vec<String> = self.removed.clone();
        for (u, m) in &self.roster {
            if m.out && !back.contains(u) {
                back.push(u.clone());
            }
        }
        let mut pks: BTreeSet<&String> = self.member_pks.keys().collect();
        pks.extend(self.out_pks.keys());
        (back, pks.len())
    }

    /// «Ripara il gruppo» (amministratore): nessuno resta tolto, impostazioni firmate di nuovo
    /// e chiave nuova per tutte le chiavi personali conosciute (anche di chi rientra). Chi non
    /// ha una chiave conosciuta la richiede e va accettato. Restituisce la consegna da mandare.
    pub fn repair(&mut self, me: &str, now: i64) -> Option<GroupMsg> {
        if self.admin_sk.is_empty() || !self.closed() {
            return None;
        }
        let (back, _) = self.repair_preview();
        let names: Vec<String> = back.iter().map(|u| crate::group_diag::short(u)).collect();
        self.note(
            now,
            format!(
                "gruppo riparato: rientrano {}",
                if names.is_empty() { "nessuno".into() } else { names.join(", ") }
            ),
        );
        self.info_at = self.info_at.max(now - 1) + 1;
        for u in &back {
            self.mark(u, self.info_at, false);
        }
        self.removed.clear();
        for (k, u) in std::mem::take(&mut self.out_pks) {
            self.member_pks.entry(k).or_insert(u);
        }
        self.doubt.clear();
        self.refused.clear();
        self.sign_current_info();
        self.rekey(me, &[], now)
    }

    /// Si deve chiedere la chiave del gruppo (richiesta di entrare).
    pub fn wants_join(&self) -> bool {
        if self.admin_sk.is_empty() && self.key.is_empty() && !self.admin_pk.is_empty() && self.admin_sig.is_empty() {
            // appena entrati con un invito che porta la chiave dell'amministratore e nessuna
            // impostazione ancora arrivata: si chiede subito (se il gruppo è aperto, la
            // richiesta non conta)
            return self.joined_at > 0;
        }
        (self.needs_key() && !(self.admin_pk.is_empty() && self.info_epoch == 0))
            || (self.closed() && !self.key.is_empty() && (self.key_hint > self.epoch || self.heal_ask))
    }

    /// Amministratore: `uid` era già nel gruppo (per segnalarlo nelle richieste).
    pub fn was_member(&self, uid: &str) -> bool {
        self.members.contains_key(uid) || self.member_pks.values().any(|u| u == uid)
    }

    /// L'amministratore toglie `uid`: impostazioni nuove firmate e, se il gruppo è su
    /// approvazione, chiave nuova per chi resta (il messaggio da mandare).
    /// Un gruppo ancora aperto diventa su approvazione: chi è tolto potrà chiedere di
    /// rientrare, e solo chi resta ha la chiave.
    pub fn kick(&mut self, me: &str, uid: &str, now: i64) -> Option<GroupMsg> {
        self.members.remove(uid);
        self.requests.retain(|r| r.uid != uid);
        if !self.removed.iter().any(|r| r == uid) {
            if self.removed.len() >= MAX_REMOVED {
                self.removed.remove(0);
            }
            self.removed.push(uid.to_string());
        }
        self.info_at = now.max(self.info_at + 1);
        self.note(now, format!("tolto {}", crate::group_diag::short(uid)));
        // con l'istante delle impostazioni: si confronta con quello di impostazioni altrui
        self.mark(uid, self.info_at, true);
        self.sign_current_info();
        self.rekey(me, &[uid.to_string()], now)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Groups {
    #[serde(default)]
    pub active: String,
    #[serde(default)]
    pub groups: Vec<Group>,
    /// gruppi lasciati (codice → quando), perché l'uscita valga anche sugli altri propri
    /// dispositivi e un gruppo lasciato non ritorni con la sincronizzazione
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub left: BTreeMap<String, i64>,
}

/// Un gruppo come lo si passa ai propri altri dispositivi (senza membri né stati: quelli
/// arrivano entrando nella stanza del gruppo).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GroupRef {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub admin: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub admin_pk: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub admin_sk: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub admin_sig: String,
    #[serde(default)]
    pub photo: String,
    #[serde(default)]
    pub info_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circuit: Option<u32>,
    #[serde(default)]
    pub joined_at: i64,
    /// gruppo su approvazione (tra i propri dispositivi: chiave, epoca, chiave personale e,
    /// per l'amministratore, i membri); mai nel repository
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub info_epoch: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub epoch: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub my_sk: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub member_pks: BTreeMap<String, String>,
    /// rimossi firmati con le impostazioni (servono a verificarne la firma)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<String>,
    /// amministratore: richieste in attesa e chiavi rifiutate, uguali su tutti i suoi
    /// dispositivi; mai nel repository
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requests: Vec<JoinRequest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roster: BTreeMap<String, Mark>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub out_pks: BTreeMap<String, String>,
}

impl GroupRef {
    /// Impostazioni firmate dalla chiave dell'amministratore che dichiarano (rimossi ed epoca compresi).
    fn signed_info(&self) -> bool {
        verify_info_sig(
            &self.code,
            &self.admin,
            &self.name,
            &self.photo,
            &self.removed,
            self.info_at,
            self.circuit,
            self.info_epoch,
            &self.admin_pk,
            &self.admin_sig,
        )
    }

    /// Senza segreti (per il repository GitHub): niente chiavi private né chiave del gruppo.
    pub fn without_secrets(mut self) -> GroupRef {
        self.admin_sk.clear();
        self.key.clear();
        self.my_sk.clear();
        self.member_pks.clear();
        self.requests.clear();
        self.refused.clear();
        self.roster.clear();
        self.out_pks.clear();
        self
    }
}

impl Groups {
    pub fn load(base: &Path) -> Groups {
        vfs::read_to_string(&base.join(GROUPS_FILE))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, base: &Path) -> std::io::Result<()> {
        crate::store::write_atomic_private(&base.join(GROUPS_FILE), serde_json::to_string_pretty(self)?.as_bytes())
    }

    pub fn active(&self) -> Option<&Group> {
        self.groups.iter().find(|g| g.code == self.active)
    }

    pub fn active_mut(&mut self) -> Option<&mut Group> {
        let code = self.active.clone();
        self.groups.iter_mut().find(|g| g.code == code)
    }

    /// Aggiunge il gruppo (se non c'è già; altrimenti nome e dati restano quelli che ha) e lo
    /// rende attivo. `now` = quando ci si entra (vedi [`Group::legacy`]).
    pub fn join(&mut self, code: &str, name: &str, now: i64) {
        self.join_with_pk(code, name, "", now);
    }

    /// Come [`Groups::join`], fissando subito `admin_pk` se presente nel link d'invito (`&k=…`).
    pub fn join_with_pk(&mut self, code: &str, name: &str, admin_pk: &str, now: i64) {
        let code = normalize(code);
        let pk = if valid_hex_len(admin_pk, 64) { admin_pk.to_string() } else { String::new() };
        // se un timestamp `left` precedente era nel futuro (> now), toglilo per permettere il rientro esplicito
        if self.left.get(&code).is_some_and(|&at| at >= now.max(1)) {
            self.left.remove(&code);
        }
        match self.groups.iter_mut().find(|g| g.code == code) {
            Some(g) => {
                if g.admin_pk.is_empty() && !pk.is_empty() {
                    g.admin_pk = pk;
                }
            }
            None => {
                let name =
                    if name.trim().is_empty() { "Gruppo di studio".to_string() } else { name.trim().to_string() };
                self.groups.push(Group {
                    code: code.clone(),
                    name,
                    admin_pk: pk,
                    joined_at: now.max(1),
                    ..Default::default()
                });
            }
        }
        self.active = code;
    }

    /// Il proprio id utente è cambiato: lo si aggiorna in tutti i gruppi (membro,
    /// amministratore, rimossi), così chi aveva creato un gruppo ne resta amministratore.
    pub fn rename_user(&mut self, old: &str, new: &str) {
        for g in &mut self.groups {
            g.rename_user(old, new);
        }
    }

    pub fn leave(&mut self, code: &str) {
        self.leave_at(code, chrono::Utc::now().timestamp());
    }

    /// Messaggio del gruppo attivo ricevuto: impostazioni, richieste, chiavi e sigillati si
    /// gestiscono qui; il resto torna all'app (vedi [`Reaction`]).
    pub fn control_in(&mut self, me: &str, msg: GroupMsg, now: i64) -> Reaction {
        let Some(g) = self.active_mut() else { return Reaction::None };
        // gruppo su approvazione: in chiaro valgono solo impostazioni, richieste e chiavi
        if g.closed()
            && !matches!(
                msg,
                GroupMsg::Info { .. } | GroupMsg::JoinReq { .. } | GroupMsg::Keys { .. } | GroupMsg::Sealed { .. }
            )
        {
            return Reaction::None;
        }
        match msg {
            GroupMsg::Sealed { epoch, data, .. } => {
                if epoch > g.epoch {
                    // chiave cambiata mentre si era via (o messaggio falso: non cambia niente,
                    // si chiede soltanto)
                    if g.closed() && !g.key.is_empty() && epoch > g.key_hint {
                        g.key_hint = epoch;
                        let mine = g.epoch;
                        g.note(now, format!("visto un sigillato di epoca {epoch} (la mia è {mine}): chiedo la chiave"));
                        return Reaction::AskKey;
                    }
                    return Reaction::None;
                }
                match g.open(epoch, &data) {
                    Some(Inner::Msg {
                        msg:
                            GroupMsg::Sealed { .. }
                            | GroupMsg::Keys { .. }
                            | GroupMsg::JoinReq { .. }
                            | GroupMsg::Info { .. },
                    }) => Reaction::None,
                    None if epoch == g.epoch => g.heal(now).map_or(Reaction::None, Reaction::Heal),
                    None => Reaction::None,
                    Some(inner) => Reaction::Open(inner),
                }
            }
            GroupMsg::JoinReq { pk, uid, name, photo, at, sig } => {
                if g.admin.is_empty() || g.admin != me || g.admin_sk.is_empty() {
                    // membro: ripete la consegna già firmata a chi l'ha persa
                    return g
                        .keys_replay(&pk, &uid, &name, &photo, at, &sig, now)
                        .map_or(Reaction::None, Reaction::Send);
                }
                match g.request_in(&pk, &uid, &name, &photo, at, &sig, now) {
                    RequestResult::Ignored | RequestResult::Pending(false) => Reaction::None,
                    RequestResult::Pending(true) => Reaction::Request { name },
                    RequestResult::Grant(k) => Reaction::Send(k),
                }
            }
            GroupMsg::Keys { epoch, at, boxes, sig } => {
                let first = g.key.is_empty();
                if g.keys_in(epoch, at, &boxes, &sig, now) {
                    Reaction::Joined { first }
                } else {
                    Reaction::None
                }
            }
            GroupMsg::Info { admin, name, photo, removed, at, pk, sig, circuit, epoch, log } => {
                let gone: Vec<String> = removed
                    .iter()
                    .filter(|r| **r != me && !g.removed.contains(r))
                    .filter_map(|r| g.members.get(r).map(|m| m.status.name.clone()))
                    .collect();
                let gname = g.name.clone();
                let code = g.code.clone();
                // amministratore: le rimozioni decise su un altro proprio dispositivo restano
                // (anche da impostazioni più vecchie delle proprie)
                if !g.admin_sk.is_empty()
                    && pk == g.admin_pk
                    && at <= now + MAX_INFO_SKEW
                    && verify_info_sig(&g.code, &admin, &name, &photo, &removed, at, circuit, epoch, &pk, &sig)
                {
                    g.note_removed(&removed, at);
                    // decisioni firmate di un altro proprio dispositivo (riammissioni comprese)
                    if let Some(log) = log.filter(|l| verify_roster(&g.code, at, l, &pk)) {
                        let had: Vec<String> = g.member_pks.values().filter(|u| !g.excluded(u)).cloned().collect();
                        let lim = now + MAX_INFO_SKEW;
                        if g.merge_roster(&log.marks, |t| t.min(lim)) {
                            g.note(now, "decisioni di un altro mio dispositivo da amministratore applicate");
                            // il cambio di chiave in sospeso si rivede con le decisioni nuove
                            if g.rekey_due && !g.key_pks.is_empty() {
                                let pks = g.key_pks.clone();
                                g.rekey_due = g.leaked_to(&pks);
                            }
                            if had.iter().any(|u| g.excluded(u)) && g.closed() {
                                if !g.rekey_due {
                                    g.rekey_due_at = now;
                                }
                                g.rekey_due = true;
                            }
                            g.drop_excluded_pks(&[]);
                            g.restore_readmitted_pks();
                        }
                    }
                }
                match g.apply_info(me, &admin, &name, &photo, &removed, at, &pk, &sig, circuit, epoch, now) {
                    InfoResult::Ignored => Reaction::None,
                    InfoResult::Applied => {
                        g.note(
                            now,
                            format!(
                                "impostazioni dell'amministratore applicate: epoca {epoch} · rimossi {}",
                                removed.len()
                            ),
                        );
                        Reaction::Applied { gone }
                    }
                    InfoResult::Removed => {
                        // l'uscita vale da quando è stata decisa: un rientro successivo con
                        // l'invito (da un altro proprio dispositivo) resta valido
                        self.leave_at(&code, at.clamp(1, now.max(1)));
                        Reaction::Removed { name: gname }
                    }
                }
            }
            other => Reaction::Plain(other),
        }
    }

    /// Esce dal gruppo e ricorda quando (vedi [`Groups::left`]).
    pub fn leave_at(&mut self, code: &str, now: i64) {
        self.groups.retain(|g| g.code != code);
        self.left.insert(code.to_string(), now.max(1));
        if self.active == code {
            self.active = self.groups.first().map(|g| g.code.clone()).unwrap_or_default();
        }
    }

    /// I propri gruppi da passare agli altri propri dispositivi.
    pub fn refs(&self) -> Vec<GroupRef> {
        self.groups
            .iter()
            .map(|g| GroupRef {
                code: g.code.clone(),
                name: g.name.clone(),
                admin: g.admin.clone(),
                admin_pk: g.admin_pk.clone(),
                admin_sk: g.admin_sk.clone(),
                admin_sig: g.admin_sig.clone(),
                photo: g.photo.clone(),
                info_at: g.info_at,
                circuit: g.circuit,
                joined_at: g.joined_at,
                info_epoch: g.info_epoch,
                key: g.key.clone(),
                epoch: g.epoch,
                my_sk: g.my_sk.clone(),
                member_pks: g.member_pks.clone(),
                removed: g.removed.clone(),
                requests: g.requests.clone(),
                refused: g.refused.clone(),
                roster: g.roster.clone(),
                out_pks: g.out_pks.clone(),
            })
            .collect()
    }

    /// Unisce i gruppi di un altro proprio dispositivo: aggiunge quelli che mancano (salvo
    /// quelli lasciati dopo esserci entrati), toglie quelli lasciati là dopo esserci entrati
    /// qui e, a parità di gruppo, tiene nome, foto e amministratore più recenti senza mai
    /// sostituire una chiave `admin_pk` già fissata con una chiave diversa. `true` se qualcosa è cambiato.
    pub fn merge_own(&mut self, refs: &[GroupRef], left: &BTreeMap<String, i64>) -> bool {
        self.merge_own_inner(refs, left, true, None)
    }

    /// Come [`Groups::merge_own`], ma per uno snapshot letto dal repository GitHub: non accetta
    /// mai `admin_sk`, limita i timestamp `left` a `now + MAX_INFO_SKEW` e non consente di
    /// sovrascrivere `admin_pk` fissate né di introdurre chiavi di amministrazione non verificate.
    pub fn merge_from_repo(&mut self, refs: &[GroupRef], left: &BTreeMap<String, i64>, now: i64) -> bool {
        self.merge_own_inner(refs, left, false, Some(now))
    }

    fn merge_own_inner(
        &mut self,
        refs: &[GroupRef],
        left: &BTreeMap<String, i64>,
        allow_admin_sk: bool,
        now_limit: Option<i64>,
    ) -> bool {
        let before = (self.refs(), self.left.clone(), self.active.clone());
        let cap_ts = |at: i64| match now_limit {
            Some(now) if now > 0 => at.min(now + MAX_INFO_SKEW),
            _ => at,
        };
        for (code, &raw_at) in left {
            let at = cap_ts(raw_at);
            let mine = self.left.entry(code.clone()).or_insert(0);
            *mine = (*mine).max(at);
            if self.groups.iter().any(|g| &g.code == code && g.joined_at <= at) {
                self.groups.retain(|g| &g.code != code);
            }
        }
        for r in refs {
            let joined_at = cap_ts(r.joined_at).max(1);
            if self.left.get(&r.code).is_some_and(|&at| at >= joined_at) {
                continue;
            }
            let r_pk_valid = !r.admin_pk.is_empty() && valid_hex_len(&r.admin_pk, 64);
            let r_sk =
                if allow_admin_sk && valid_hex_len(&r.admin_sk, 64) { r.admin_sk.clone() } else { String::new() };
            match self.groups.iter_mut().find(|g| g.code == r.code) {
                None => {
                    let info_at = cap_ts(r.info_at);
                    // dal repository (non fidato) l'epoca e i rimossi valgono solo se firmati; chiave
                    // del gruppo, chiave personale e chiavi dei membri solo dai propri dispositivi
                    let ok = allow_admin_sk || (r_pk_valid && info_at == r.info_at && r.signed_info());
                    self.groups.push(Group {
                        code: r.code.clone(),
                        name: r.name.clone(),
                        admin: r.admin.clone(),
                        admin_pk: if r_pk_valid { r.admin_pk.clone() } else { String::new() },
                        admin_sk: r_sk,
                        admin_sig: r.admin_sig.clone(),
                        photo: r.photo.clone(),
                        info_at,
                        circuit: r.circuit,
                        joined_at,
                        info_epoch: if ok { r.info_epoch } else { 0 },
                        key: if allow_admin_sk { r.key.clone() } else { String::new() },
                        epoch: if allow_admin_sk { r.epoch } else { 0 },
                        my_sk: if allow_admin_sk { r.my_sk.clone() } else { String::new() },
                        member_pks: if allow_admin_sk { r.member_pks.clone() } else { BTreeMap::new() },
                        removed: if ok { r.removed.clone() } else { Vec::new() },
                        requests: if allow_admin_sk { r.requests.clone() } else { Vec::new() },
                        refused: if allow_admin_sk { r.refused.clone() } else { Vec::new() },
                        roster: if allow_admin_sk { r.roster.clone() } else { BTreeMap::new() },
                        out_pks: if allow_admin_sk { r.out_pks.clone() } else { BTreeMap::new() },
                        ..Default::default()
                    });
                }
                Some(g) => {
                    // una chiave amministratore già fissata non si sovrascrive mai con una chiave diversa
                    if !g.admin_pk.is_empty() && r.admin_pk != g.admin_pk {
                        continue;
                    }
                    let info_at = cap_ts(r.info_at);
                    // i rimossi di adesso restano ricordati anche se arrivano impostazioni più nuove
                    if allow_admin_sk {
                        g.seed_roster();
                    }
                    // impostazioni più recenti: solo se firmate dalla stessa chiave (un altro
                    // dispositivo o il repository non possono sostituire l'amministratore)
                    let signed = r_pk_valid && info_at == r.info_at && r.signed_info();
                    // una chiave non ancora fissata si adotta solo con una firma che la verifica
                    let can_adopt_pk = g.admin_pk.is_empty() && signed;
                    if info_at > g.info_at && (signed || (r.admin_pk.is_empty() && g.admin_pk.is_empty())) {
                        g.name = r.name.clone();
                        g.photo = r.photo.clone();
                        g.circuit = r.circuit;
                        g.info_at = info_at;
                        if !r.admin.is_empty() && (g.admin_pk.is_empty() || r.admin_pk == g.admin_pk) {
                            g.admin = r.admin.clone();
                        }
                        if can_adopt_pk {
                            g.admin_pk = r.admin_pk.clone();
                        }
                        if !r.admin_sig.is_empty()
                            && (can_adopt_pk || (!g.admin_pk.is_empty() && r.admin_pk == g.admin_pk))
                        {
                            g.admin_sig = r.admin_sig.clone();
                        }
                        if signed {
                            g.removed = r.removed.clone();
                        }
                    }
                    if g.admin.is_empty() && !r.admin.is_empty() {
                        g.admin = r.admin.clone();
                    }
                    if can_adopt_pk {
                        g.admin_pk = r.admin_pk.clone();
                    }
                    if allow_admin_sk && g.admin_sk.is_empty() && !r_sk.is_empty() {
                        // accetta admin_sk solo se corrisponde a admin_pk (o se admin_pk è vuota)
                        let matches_pk = g.admin_pk.is_empty()
                            || hex_dec::<32>(&r_sk)
                                .and_then(|b| k256::schnorr::SigningKey::from_bytes(&k256::FieldBytes::from(b)).ok())
                                .is_some_and(|sk| hex_enc(&sk.verifying_key().to_bytes()) == g.admin_pk);
                        if matches_pk {
                            g.admin_sk = r_sk;
                        }
                    }
                    // chiave del gruppo: quella dell'epoca più recente, con la chiave personale a
                    // cui era stata data (così tutti i propri dispositivi aprono le stesse)
                    // (a parità di epoca, con chiavi diverse, vince ovunque la stessa, vedi
                    // `Group::keys_in`; la si cambia solo se è arrivata a chi qui risulta tolto)
                    let tie = r.epoch == g.epoch && !g.key.is_empty() && r.key != g.key && key_wins(&r.key, &g.key);
                    // chi aveva la chiave da qui prima di sapere delle rimozioni decise altrove
                    let had: Vec<String> = g.member_pks.values().filter(|u| !g.excluded(u)).cloned().collect();
                    let mut adopted = false;
                    if allow_admin_sk && !r.key.is_empty() && (g.key.is_empty() || r.epoch > g.epoch || tie) {
                        g.key = r.key.clone();
                        g.epoch = r.epoch;
                        if !r.my_sk.is_empty() {
                            g.my_sk = r.my_sk.clone();
                        }
                        adopted = true;
                    }
                    if allow_admin_sk && g.my_sk.is_empty() && !r.my_sk.is_empty() {
                        g.my_sk = r.my_sk.clone();
                    }
                    if allow_admin_sk || signed {
                        g.info_epoch = g.info_epoch.max(r.info_epoch);
                    }
                    g.info_epoch = g.info_epoch.max(g.epoch);
                    if allow_admin_sk {
                        for (k, v) in &r.member_pks {
                            g.member_pks.entry(k.clone()).or_insert_with(|| v.clone());
                        }
                        for x in &r.refused {
                            if !g.refused.contains(x) {
                                g.refused.push(x.clone());
                            }
                        }
                        if g.refused.len() > 200 {
                            let extra = g.refused.len() - 200;
                            g.refused.drain(..extra);
                        }
                        for q in &r.requests {
                            if let Some(x) = g.requests.iter_mut().find(|x| x.pk == q.pk) {
                                if q.at > x.at {
                                    *x = q.clone();
                                }
                            } else if g.requests.len() < MAX_REQUESTS {
                                g.requests.push(q.clone());
                            }
                        }
                        // decisioni su chi è tolto: per ognuno la più recente (a pari istante
                        // vince la rimozione); l'elenco firmato si rifà se cambia
                        g.merge_roster(&r.roster, cap_ts);
                        for (k, u) in &r.out_pks {
                            if !g.out_pks.contains_key(k) && !g.member_pks.contains_key(k) {
                                g.note_out_pk(k, u);
                            }
                        }
                        if g.reconcile_removed() {
                            g.info_at += 1;
                            g.sign_current_info();
                        }
                        if !g.admin_sk.is_empty() && g.closed() {
                            // la chiave che si ha (o quella appena presa) è arrivata a chi ora
                            // risulta tolto: va cambiata
                            if adopted {
                                g.rekey_due = r.member_pks.values().any(|u| g.excluded(u));
                            } else if had.iter().any(|u| g.excluded(u)) {
                                g.rekey_due = true;
                            }
                        }
                    }
                    // chi è tra i rimossi non ha più chiavi; le richieste già decise (accettate
                    // o rifiutate su un altro dispositivo) non restano in attesa
                    if allow_admin_sk {
                        g.drop_excluded_pks(&[]);
                        g.restore_readmitted_pks();
                    } else {
                        let removed = g.removed.clone();
                        g.member_pks.retain(|_, u| !removed.contains(u));
                    }
                    let (pks, refused) = (g.member_pks.clone(), g.refused.clone());
                    g.requests.retain(|q| !pks.contains_key(&q.pk) && !refused.contains(&q.pk));
                }
            }
        }
        if !self.groups.iter().any(|g| g.code == self.active) {
            self.active = self.groups.first().map(|g| g.code.clone()).unwrap_or_default();
        }
        (self.refs(), self.left.clone(), self.active.clone()) != before
    }
}

const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Codice di un nuovo gruppo (80 bit): «K7QM-4TZP-9WXR-2HDA».
pub fn new_code() -> String {
    let mut b = [0u8; 16];
    getrandom::getrandom(&mut b).expect("generatore casuale");
    let c: Vec<char> = b.iter().map(|x| ALPHABET[(*x as usize) % 32] as char).collect();
    c.chunks(4).map(|g| g.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}

/// Codice nella forma usata per la stanza e per l'archivio.
pub fn normalize(code: &str) -> String {
    let c: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    c.as_bytes().chunks(4).map(|g| String::from_utf8_lossy(g).to_string()).collect::<Vec<_>>().join("-")
}

/// Stanza dei membri di un gruppo.
pub fn room(code: &str) -> crate::p2p::Room {
    crate::p2p::Room::derive_code("gruppo", &normalize(code).replace('-', ""))
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(hex) = s.get(i + 1..i + 3) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Link d'invito: apre la web app (o l'app) sulla scheda Gruppo con il codice già inserito.
pub fn invite_link(code: &str, name: &str) -> String {
    invite_link_pinned(code, name, "")
}

/// Come [`invite_link`], includendo la chiave pubblica dell'amministratore (`&k=…`) per fissarla
/// subito all'ingresso e prevenire l'usurpazione TOFU del ruolo di amministratore.
pub fn invite_link_pinned(code: &str, name: &str, admin_pk: &str) -> String {
    let base = format!("{APP_URL}#g={}&n={}", normalize(code).replace('-', ""), enc(name));
    if valid_hex_len(admin_pk, 64) {
        format!("{base}&k={admin_pk}")
    } else {
        base
    }
}

/// Codice, nome e chiave pubblica dell'amministratore (facoltativa) da un link d'invito o codice.
pub fn parse_invite_full(text: &str) -> Option<(String, String, String)> {
    let t = text.trim();
    if let Some(i) = t.find("g=") {
        let frag = &t[i..];
        let mut code = String::new();
        let mut name = String::new();
        let mut pk = String::new();
        for kv in frag.split('&') {
            if let Some(v) = kv.strip_prefix("g=") {
                code = v.to_string();
            } else if let Some(v) = kv.strip_prefix("n=") {
                name = dec(v);
            } else if let Some(v) = kv.strip_prefix("k=") {
                let cand = v.trim().to_ascii_lowercase();
                if valid_hex_len(&cand, 64) {
                    pk = cand;
                }
            }
        }
        let code = normalize(&code);
        return (code.replace('-', "").len() == 16).then_some((code, name, pk));
    }
    let code = normalize(t);
    (code.replace('-', "").len() == 16).then_some((code, String::new(), String::new()))
}

/// Codice e nome da un link d'invito o da un codice scritto a mano.
pub fn parse_invite(text: &str) -> Option<(String, String)> {
    parse_invite_full(text).map(|(c, n, _)| (c, n))
}

// ---------- tempo di studio ----------

impl From<DevLog> for StudyLog {
    fn from(d: DevLog) -> StudyLog {
        StudyLog {
            days: d.days,
            pts: d.pts,
            what: d.what,
            by_exam: d.by_exam,
            debuff_until: d.debuff_until,
            focus_broken: d.focus_broken,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StudyLog {
    #[serde(default)]
    pub days: BTreeMap<String, u64>,
    /// durata dei pit stop finiti, per giorno (solo gli ultimi giorni)
    #[serde(default)]
    pub pits: BTreeMap<String, Vec<u64>>,
    /// su cosa si è studiato, per giorno: attività → secondi (solo le ultime settimane)
    #[serde(default)]
    pub what: BTreeMap<String, BTreeMap<String, u64>>,
    /// ore per esame (voce dell'agenda, vedi [`crate::agenda`]), per giorno: restano per sempre. Solo
    /// il tempo di cui si sa l'esame: la somma di un giorno non supera mai `days`
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub by_exam: BTreeMap<String, BTreeMap<String, u64>>,
    /// punti per giorno (vedi [`crate::score`])
    #[serde(default)]
    pub pts: BTreeMap<String, f64>,
    /// lo studio fatto sugli altri propri dispositivi (id del dispositivo → registro): i
    /// totali sono la somma (vedi [`StudyLog::combined`])
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub others: BTreeMap<String, DevLog>,
    /// blocco di concentrazione in corso su questo dispositivo: resta scritto finché non si
    /// chiude da sé (scadenza); se sparisce prima, è una rottura (vedi [`StudyLog::focus_break`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<FocusBlock>,
    /// malus per una concentrazione rotta: fino a quest'istante (secondi Unix) il moltiplicatore
    /// vale [`DEBUFF_MULT`], al posto di tutti gli altri
    #[serde(default, skip_serializing_if = "is_zero")]
    pub debuff_until: i64,
    /// ultima concentrazione rotta a forza (secondi Unix): qui, o su un altro proprio dispositivo
    /// e già seguita qui (vedi [`StudyLog::focus_broken_elsewhere`])
    #[serde(default, skip_serializing_if = "is_zero")]
    pub focus_broken: i64,
    /// taglio fatto qui all'ultima rottura (giorno → punti) e inizio di quel blocco: se si scopre
    /// che un altro proprio dispositivo aveva rotto lo stesso blocco prima, lo si restituisce
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub focus_cut: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub focus_cut_start: i64,
    /// la sessione di studio aperta qui, tratto per tratto (vedi [`SessLedger`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sess: Option<SessLedger>,
    /// le sessioni finite qui di recente (ultime [`SESS_KEEP_SECS`])
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub past: Vec<SessLedger>,
    /// versione della riparazione automatica dei flush fantasma già applicata
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub repair_ver: u32,
    /// altri propri dispositivi rispetto ai quali è già stata eseguita la dedup storica (legacy)
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub deduped_devs: BTreeSet<String>,
    /// giorno (`YYYY-MM-DD`) in cui è stata avviata per la prima volta questa versione: limita le
    /// euristiche storiche ai giorni `<= repair_cutoff_day`
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repair_cutoff_day: String,
    /// giorni (`YYYY-MM-DD`) già riparati o scartati dall'utente nel controllo ore sospette
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub suspect_handled: BTreeSet<String>,
    /// altri propri dispositivi → giorno del primo collegamento (`YYYY-MM-DD`) per dedup storica
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dedup_peers: BTreeMap<String, String>,
}

/// I tratti di studio di una sessione su questo dispositivo, come sono entrati nel registro
/// (con il moltiplicatore e l'attività di ognuno, senza le soste). Se si scopre che un altro
/// proprio dispositivo era in pista nello stesso momento e la sua sessione era iniziata prima,
/// il tratto in comune si toglie esattamente da qui (vedi [`StudyLog::sess_undo`] e
/// [`StudyLog::overlap_undo`]), senza toccare lo studio fatto prima o dopo.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SessLedger {
    /// inizio della sessione (secondi Unix)
    pub start: i64,
    /// fine (0 finché è aperta)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub end: i64,
    #[serde(default)]
    pub segs: Vec<StudySeg>,
}

/// Un tratto di studio registrato: `start..end` con moltiplicatore `mult`, attività `what` e
/// punti di bonus della concentrazione `bonus`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct StudySeg {
    pub start: i64,
    pub end: i64,
    pub mult: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub what: String,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub bonus: f64,
    /// voce dell'agenda (vuoto: non si sa)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub exam: String,
}

/// Sessioni finite che si ricordano (per confrontarle con quelle degli altri propri dispositivi).
pub const SESS_KEEP_SECS: i64 = 7 * 86_400;

/// Chi segue la telecamera della gara tra chi è in pista (`(id, sono io)`): chi si è scelto a mano;
/// se no la propria macchina; se non si è in pista uno a caso (`seed`), lo stesso (`last`) finché
/// resta in pista. `None` se in pista non c'è nessuno.
pub fn camera_car(chosen: Option<&str>, last: Option<&str>, racing: &[(&str, bool)], seed: u64) -> Option<String> {
    let on = |id: Option<&str>| racing.iter().find(|(r, _)| Some(*r) == id);
    let any = || racing.get(seed.checked_rem(racing.len() as u64)? as usize);
    let pick = on(chosen).or_else(|| racing.iter().find(|(_, me)| *me)).or_else(|| on(last)).or_else(any);
    pick.map(|(id, _)| id.to_string())
}
const SESS_KEEP_MAX: usize = 80;

/// Decisione per una sessione di studio trovata ancora aperta dopo un intervallo `since..now`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapAction {
    Keep(i64),
    AskStop(i64),
    Abandon(i64),
}

/// Classifica un intervallo `since..now` su una sessione aperta:
/// - con concentrazione (`focus_until > 0`): abbandona alla scadenza se sono passati >30′ dopo la
///   fine (con gap ≥2 h), oppure a `since` se il gap è ≥6 h; altrimenti continua.
/// - senza concentrazione: mantiene fino a 2 h (studio su carta), chiude chiedendo conferma tra
///   2 h e 6 h nello stesso giorno locale, abbandona a `since` se attraversa mezzanotte o se ≥6 h.
pub fn classify_study_gap<Tz: TimeZone>(since: i64, now: i64, focus_until: i64, tz: &Tz) -> GapAction {
    if now <= since {
        return GapAction::Keep(since);
    }
    let gap = now - since;
    if focus_until > 0 {
        if now > focus_until + 30 * 60 && gap >= 2 * 3600 {
            GapAction::Abandon(focus_until.max(since).min(now))
        } else if gap >= MAX_RUN {
            GapAction::Abandon(since)
        } else {
            GapAction::Keep(now)
        }
    } else if gap < 2 * 3600 {
        GapAction::Keep(now)
    } else if gap >= MAX_RUN || Clock::new(since, tz).today != Clock::new(now, tz).today {
        GapAction::Abandon(since)
    } else {
        GapAction::AskStop(now)
    }
}

/// Sessione ritrovata all'avvio: `Some(fine)` se va chiusa lì, `None` se si riprende. Si chiude un
/// tratto fermo da 6 ore, o col blocco scaduto mentre l'app non girava: il tempo da chiusa conta al
/// massimo fino alla scadenza. In pista `since` è l'ultimo salvataggio (ogni pochi secondi); al pit
/// stop è l'inizio della sosta, quindi vale la tolleranza di 30′ dopo la scadenza.
pub fn restore_end(since: i64, now: i64, focus_until: i64, in_pista: bool) -> Option<i64> {
    let scaduto =
        focus_until > 0 && if in_pista { now > focus_until && now - since > 120 } else { now > focus_until + 30 * 60 };
    if since <= 0 || !(scaduto || now - since >= MAX_RUN) {
        return None;
    }
    let coperto = focus_until > since && now > focus_until && focus_until - since < MAX_RUN;
    Some(if coperto { focus_until } else { since })
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

/// La parte di uno stato dovuta alla sessione in corso: punti e secondi di oggi, settimana, mese
/// e in tutto. Chi guarda la toglie a un dispositivo la cui sessione è iniziata dopo quella di
/// un altro dispositivo dello stesso utente (cederà: il tempo in comune conta una volta).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SessPart {
    pub pts: [f64; 4],
    pub secs: [u64; 4],
}

/// Un blocco di concentrazione: inizio e fine previsti (secondi Unix), punti totali all'inizio e
/// ultima volta che lo si è visto attivo.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FocusBlock {
    pub start: i64,
    pub until: i64,
    pub pts0: f64,
    pub alive: i64,
    /// punti dovuti al bonus della concentrazione fatti nel blocco (fino a «Termina»)
    #[serde(default)]
    pub bonus: f64,
    /// bandiera gialla: «Termina» premuto a quest'istante col blocco ancora attivo (0 = no)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stop: i64,
    /// rientrato in pista dopo la bandiera gialla, prima della fine del blocco
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resumed: bool,
    /// rotture già viste sugli altri propri dispositivi quando il blocco è partito: quelle non lo
    /// chiudono (erano di un blocco precedente)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub seen: i64,
    /// versione dell'app che teneva il blocco l'ultima volta che era attivo (vuoto: versione
    /// precedente a questo campo). Se il blocco si spegne prima della fine e l'app ora è un'altra,
    /// l'ha spento l'aggiornamento: riparte, senza malus.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app: String,
}

impl FocusBlock {
    /// A `at` il blocco è fatto: mancava al più un minuto (un decimo dei blocchi corti). Due propri
    /// dispositivi non hanno gli orologi uguali e non vedono la fine nello stesso istante.
    pub fn done_at(&self, at: i64) -> bool {
        at >= self.until - 60.min((self.until - self.start).max(0) / 10)
    }
    /// «Termina» premuto davvero prima della fine.
    fn quit_early(&self) -> bool {
        self.stop > 0 && !self.done_at(self.stop)
    }
    /// Bandiera gialla in corso a `now`: «Termina» col blocco attivo, fino alla sua fine.
    pub fn yellow(&self, now: i64) -> bool {
        self.quit_early() && now < self.until
    }
}

/// Malus di una concentrazione rotta prima della fine: moltiplicatore e durata.
pub const DEBUFF_MULT: f64 = 0.5;
pub const DEBUFF_SECS: i64 = 30 * 60;

/// Punti persi rompendo il blocco `b` all'istante `at` con `total` punti in tutto: i punti fatti
/// nel blocco valgono fino alla metà, tanto meno quanto prima lo si rompe (rotto subito: metà;
/// a un passo dalla fine: quasi niente).
pub fn break_penalty(b: &FocusBlock, at: i64, total: f64) -> f64 {
    let earned = (total - b.pts0).max(0.0);
    let span = (b.until - b.start).max(1) as f64;
    let left = ((b.until - at) as f64 / span).clamp(0.0, 1.0);
    (earned * 0.5 * left).round()
}

/// Lo studio fatto su un dispositivo, come lo si passa agli altri propri dispositivi.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct DevLog {
    #[serde(default)]
    pub days: BTreeMap<String, u64>,
    #[serde(default)]
    pub pts: BTreeMap<String, f64>,
    /// su cosa (solo le ultime settimane)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub what: BTreeMap<String, BTreeMap<String, u64>>,
    /// ore per esame (vedi [`StudyLog::by_exam`])
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub by_exam: BTreeMap<String, BTreeMap<String, u64>>,
    /// malus in corso (vedi [`StudyLog::debuff_until`]): vale per tutti i propri dispositivi
    #[serde(default, skip_serializing_if = "is_zero")]
    pub debuff_until: i64,
    /// concentrazione rotta a forza su quel dispositivo (vedi [`StudyLog::focus_broken`])
    #[serde(default, skip_serializing_if = "is_zero")]
    pub focus_broken: i64,
    /// sessioni finite di recente su quel dispositivo (inizio, fine)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<(i64, i64)>,
}

fn monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

impl StudyLog {
    pub fn load(base: &Path) -> StudyLog {
        let mut log: StudyLog = vfs::read_to_string(&base.join(LOG_FILE))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        // giorni registrati prima del punteggio: un punto al secondo
        let missing: Vec<(String, u64)> =
            log.days.iter().filter(|(d, _)| !log.pts.contains_key(*d)).map(|(d, s)| (d.clone(), *s)).collect();
        for (d, s) in missing {
            log.pts.insert(d, s as f64);
        }
        log
    }

    pub fn save(&self, base: &Path) -> std::io::Result<()> {
        vfs::write(&base.join(LOG_FILE), serde_json::to_string(self)?.as_bytes())
    }

    /// Lo studio fatto su questo dispositivo, da passare agli altri propri dispositivi.
    pub fn own(&self) -> DevLog {
        DevLog {
            days: self.days.clone(),
            pts: self.pts.clone(),
            what: self.what.clone(),
            by_exam: self.by_exam.clone(),
            debuff_until: self.debuff_until,
            focus_broken: self.focus_broken,
            sessions: self.past.iter().filter(|l| l.end > l.start).map(|l| (l.start, l.end)).collect(),
        }
    }

    /// Registro arrivato dall'altro proprio dispositivo `dev` (sostituisce il precedente: è
    /// lui a sapere quanto ha studiato). `true` se è cambiato.
    pub fn set_other(&mut self, dev: &str, log: DevLog) -> bool {
        if dev.is_empty() || self.others.get(dev) == Some(&log) {
            return false;
        }
        self.others.insert(dev.to_string(), log);
        self.settle_double_break();
        true
    }

    /// Questo dispositivo più gli altri propri: i numeri da mostrare e da mandare al gruppo
    /// (una sessione di studio è aperta su un dispositivo alla volta, quindi niente doppioni).
    pub fn combined(&self) -> StudyLog {
        let mut out = StudyLog { pits: self.pits.clone(), ..self.own().into() };
        for o in self.others.values() {
            out.debuff_until = out.debuff_until.max(o.debuff_until);
            out.focus_broken = out.focus_broken.max(o.focus_broken);
            for (d, v) in &o.days {
                *out.days.entry(d.clone()).or_default() += v;
            }
            for (d, v) in &o.pts {
                *out.pts.entry(d.clone()).or_default() += v;
            }
            for (d, m) in &o.what {
                let e = out.what.entry(d.clone()).or_default();
                for (k, v) in m {
                    *e.entry(k.clone()).or_default() += v;
                }
            }
            for (d, m) in &o.by_exam {
                let e = out.by_exam.entry(d.clone()).or_default();
                for (k, v) in m {
                    *e.entry(k.clone()).or_default() += v;
                }
            }
        }
        out
    }

    /// Mette (o toglie, con `add` falso) il tratto `start..end` alle ore dell'esame `exam`, diviso
    /// alle mezzanotti. Il tempo e i punti non cambiano.
    fn exam_span<Tz: TimeZone>(&mut self, start: i64, end: i64, exam: &str, add: bool, tz: &Tz) {
        if exam.is_empty() {
            return;
        }
        let mut cur = start;
        while cur < end {
            let day = Clock::new(cur, tz).today;
            let next = midnight(tz, day + Duration::days(1));
            let stop = if next > cur { end.min(next) } else { end };
            let (key, secs) = (day.format("%Y-%m-%d").to_string(), (stop - cur) as u64);
            let m = self.by_exam.entry(key.clone()).or_default();
            let v = m.entry(exam.to_string()).or_default();
            *v = if add { *v + secs } else { v.saturating_sub(secs) };
            m.retain(|_, v| *v > 0);
            if m.is_empty() {
                self.by_exam.remove(&key);
            }
            cur = stop;
        }
    }

    /// La sessione aperta era di un altro esame: le sue ore passano a `exam`, e l'attività `old`
    /// (il nome di prima) diventa `new`. Quiz, flashcard e libri fatti nella sessione restano del
    /// loro esame. Tempo e punti restano identici.
    pub fn sess_exam<Tz: TimeZone>(&mut self, exam: &str, old: &str, new: &str, tz: &Tz) {
        let Some(mut l) = self.sess.take() else { return };
        let tidy = |s: &str| if s.trim().is_empty() { "Studio".to_string() } else { s.trim().to_string() };
        let (old, new) = (tidy(old), tidy(new));
        for g in l.segs.iter_mut().filter(|g| g.what == old) {
            self.exam_span(g.start, g.end, &g.exam, false, tz);
            self.exam_span(g.start, g.end, exam, true, tz);
            g.exam = exam.to_string();
            let mut cur = g.start;
            while cur < g.end {
                let day = Clock::new(cur, tz).today;
                let next = midnight(tz, day + Duration::days(1));
                let stop = if next > cur { g.end.min(next) } else { g.end };
                if let Some(m) = self.what.get_mut(&day.format("%Y-%m-%d").to_string()) {
                    let secs = m.get(&old).copied().unwrap_or(0).min((stop - cur) as u64);
                    if let Some(v) = m.get_mut(&old) {
                        *v -= secs;
                    }
                    *m.entry(new.clone()).or_default() += secs;
                    m.retain(|_, v| *v > 0);
                }
                cur = stop;
            }
            g.what = new.clone();
        }
        self.sess = Some(l);
    }

    /// Secondi per esame tra due giorni compresi.
    pub fn exam_secs(&self, from: NaiveDate, to: NaiveDate) -> BTreeMap<String, u64> {
        let key = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
        let mut out = BTreeMap::new();
        if from > to {
            return out;
        }
        for (e, s) in self.by_exam.range(key(from)..=key(to)).flat_map(|(_, m)| m) {
            *out.entry(e.clone()).or_default() += s;
        }
        out
    }

    /// Registra un pit stop finito (dimentica quelli di più di una settimana fa).
    pub fn add_pit(&mut self, day: NaiveDate, secs: u64) {
        let key = day.format("%Y-%m-%d").to_string();
        self.pits.entry(key).or_default().push(secs);
        let old = (day - Duration::days(7)).format("%Y-%m-%d").to_string();
        self.pits.retain(|k, _| *k >= old);
    }

    pub fn pits(&self, day: NaiveDate) -> Vec<u64> {
        self.pits.get(&day.format("%Y-%m-%d").to_string()).cloned().unwrap_or_default()
    }

    pub fn add(&mut self, day: NaiveDate, secs: u64) {
        *self.days.entry(day.format("%Y-%m-%d").to_string()).or_default() += secs;
    }

    /// Registra il tratto di studio `start..end` (secondi Unix) dividendolo alle mezzanotti del
    /// fuso `tz`: le 23:00–01:00 sono un'ora per giorno.
    /// `what` è l'attività (es. «Quiz · Chimica»), per il calendario del gruppo.
    pub fn add_span<Tz: TimeZone>(&mut self, start: i64, end: i64, what: &str, tz: &Tz) {
        let mut cur = start;
        let mut last = None;
        while cur < end {
            let day = Clock::new(cur, tz).today;
            let next = midnight(tz, day + Duration::days(1));
            let stop = if next > cur { end.min(next) } else { end };
            self.add(day, (stop - cur) as u64);
            let label = if what.trim().is_empty() { "Studio" } else { what.trim() };
            let key = day.format("%Y-%m-%d").to_string();
            *self.what.entry(key).or_default().entry(label.to_string()).or_default() += (stop - cur) as u64;
            last = Some(day);
            cur = stop;
        }
        if let Some(day) = last {
            let old = (day - Duration::days(WHAT_DAYS as i64 + 7)).format("%Y-%m-%d").to_string();
            self.what.retain(|k, _| *k >= old);
        }
    }

    /// Punti del tratto `start..end` con moltiplicatore `mult`, divisi alle mezzanotti.
    pub fn add_points<Tz: TimeZone>(&mut self, start: i64, end: i64, mult: f64, tz: &Tz) {
        let mut cur = start;
        while cur < end {
            let day = Clock::new(cur, tz).today;
            let next = midnight(tz, day + Duration::days(1));
            let stop = if next > cur { end.min(next) } else { end };
            let key = day.format("%Y-%m-%d").to_string();
            *self.pts.entry(key).or_default() += (stop - cur) as f64 * mult;
            cur = stop;
        }
    }

    /// Punti in più a `at`, senza tempo (le giuste di fila di un quiz).
    pub fn add_extra<Tz: TimeZone>(&mut self, at: i64, pts: f64, tz: &Tz) {
        let day = Clock::new(at, tz).today.format("%Y-%m-%d").to_string();
        *self.pts.entry(day).or_default() += pts;
    }

    /// Si apre una sessione di studio a `start`: da qui si annotano i suoi tratti.
    /// Il proprio mezzo di ieri a quest'ora: punti che si avevano e velocità (punti al secondo, 0
    /// se si era fermi). `None` se ieri non si è studiato, o non si sa quando. I tratti sono quelli
    /// di questo dispositivo, riportati al totale della giornata.
    pub fn ghost<Tz: TimeZone>(&self, now: i64, tz: &Tz) -> Option<(f64, f64)> {
        let t = now - 86_400;
        let day = tz.timestamp_opt(t, 0).single()?.date_naive();
        let from = tz.from_local_datetime(&day.and_time(chrono::NaiveTime::MIN)).earliest()?.timestamp();
        let to = from + 86_400;
        let total = *self.combined().pts.get(&day.format("%Y-%m-%d").to_string())?;
        let (mut all, mut then, mut speed) = (0.0, 0.0, 0.0);
        for s in self.past.iter().chain(self.sess.iter()).flat_map(|l| l.segs.iter()) {
            let (a, b) = (s.start.max(from), s.end.min(to));
            if a >= b {
                continue;
            }
            let part = |until: i64| {
                let len = (b.min(until) - a).max(0) as f64;
                len * (s.mult + s.bonus / (s.end - s.start) as f64)
            };
            all += part(b);
            then += part(t);
            if (a..b).contains(&t) {
                speed = part(b) / (b - a) as f64;
            }
        }
        (total > 0.0 && all > 0.0).then_some((then * total / all, speed * total / all))
    }

    pub fn sess_begin(&mut self, start: i64) {
        self.sess_close_orphan(start);
        self.sess = Some(SessLedger { start, ..Default::default() });
    }

    /// Chiude una sessione rimasta aperta (es. app chiusa a forza senza concentrazione):
    /// la fine è quella dell'ultimo tratto registrato (mai `now`, per non togliere tempo in
    /// più all'altro proprio dispositivo). Ritorna `true` se c'era una sessione da chiudere.
    pub fn sess_close_orphan(&mut self, now: i64) -> bool {
        let Some(mut l) = self.sess.take() else { return false };
        if !l.segs.is_empty() {
            l.end = l.segs.iter().map(|g| g.end).max().unwrap_or(l.start).max(l.start);
            self.past.push(l);
        }
        self.past.retain(|l| now - l.end < SESS_KEEP_SECS);
        if self.past.len() > SESS_KEEP_MAX {
            self.past.drain(..self.past.len() - SESS_KEEP_MAX);
        }
        true
    }

    /// Tratto di studio `start..end` della sessione aperta: tempo, attività, punti con `mult` e
    /// bonus della concentrazione `bonus` nel registro, e il tratto annotato nella sessione.
    pub fn add_seg<Tz: TimeZone>(&mut self, start: i64, end: i64, what: &str, mult: f64, bonus: f64, tz: &Tz) {
        self.add_exam_seg(start, end, what, "", mult, bonus, tz);
    }

    /// Come [`StudyLog::add_seg`], per l'esame `exam` (voce dell'agenda; vuoto: non si sa).
    #[allow(clippy::too_many_arguments)]
    pub fn add_exam_seg<Tz: TimeZone>(
        &mut self,
        start: i64,
        end: i64,
        what: &str,
        exam: &str,
        mult: f64,
        bonus: f64,
        tz: &Tz,
    ) {
        if end <= start {
            return;
        }
        self.add_span(start, end, what, tz);
        self.exam_span(start, end, exam, true, tz);
        self.add_points(start, end, mult, tz);
        let before = self.focus.as_ref().map(|b| b.bonus).unwrap_or(0.0);
        self.focus_bonus(bonus);
        let bonus = self.focus.as_ref().map(|b| b.bonus).unwrap_or(0.0) - before;
        let what = if what.trim().is_empty() { "Studio" } else { what.trim() };
        if let Some(l) = self.sess.as_mut() {
            match l.segs.last_mut() {
                // continua il tratto di prima (stesso moltiplicatore e attività)
                Some(x) if x.end == start && x.what == what && x.exam == exam && (x.mult - mult).abs() < 1e-12 => {
                    x.end = end;
                    x.bonus += bonus;
                }
                _ => l.segs.push(StudySeg { start, end, mult, what: what.to_string(), bonus, exam: exam.to_string() }),
            }
        }
    }

    /// La sessione è finita a `now`: resta tutto nel registro e la si ricorda per un po'.
    pub fn sess_end(&mut self, now: i64) {
        if let Some(mut l) = self.sess.take() {
            if !l.segs.is_empty() {
                l.end = now.max(l.start);
                self.past.push(l);
            }
        }
        self.past.retain(|l| now - l.end < SESS_KEEP_SECS);
        if self.past.len() > SESS_KEEP_MAX {
            self.past.drain(..self.past.len() - SESS_KEEP_MAX);
        }
    }

    /// Ripara una tantum (`repair_ver = 1`) i flush fantasma da `MAX_RUN` (6 h) causati da
    /// sessioni rimaste aperte in sonno/chiusura forzata:
    /// - Passo 1: sui ledger in `past`/`sess`, cerca catene contigue ≥ `MAX_RUN` dopo un buco >60 s
    ///   e rimuove esattamente i primi `MAX_RUN` secondi preservando eventuale coda reale.
    /// - Passo 2: sui giorni già usciti da `past`, rimuove giorni con esattamente `MAX_RUN` (21600 s)
    ///   in una sola attività.
    pub fn repair_phantom_flushes<Tz: TimeZone>(&mut self, tz: &Tz) -> u64 {
        if self.repair_ver >= 1 {
            return 0;
        }
        self.repair_ver = 1;
        let mut removed: u64 = 0;

        let repair_ledger = |log: &mut StudyLog, mut l: SessLedger, tz: &Tz| -> (SessLedger, u64) {
            let mut cut_secs: u64 = 0;
            let segs = std::mem::take(&mut l.segs);
            let mut new_segs: Vec<StudySeg> = Vec::with_capacity(segs.len());
            let mut prev_end = l.start;
            let mut i = 0;
            while i < segs.len() {
                if segs[i].start > prev_end + 60 {
                    let mut k = i;
                    while k + 1 < segs.len() {
                        let a = &segs[k];
                        let b = &segs[k + 1];
                        let same_kind = b.start == a.end && b.what == segs[i].what && b.exam == segs[i].exam;
                        let same_mult = (b.mult - a.mult).abs() < 1e-12 || Clock::new(b.start, tz).day0 == b.start;
                        if same_kind && same_mult {
                            k += 1;
                        } else {
                            break;
                        }
                    }
                    let orig_end_of_k = segs[k].end;
                    if orig_end_of_k - segs[i].start >= MAX_RUN {
                        let cut_until = segs[i].start + MAX_RUN;
                        for g in &segs[i..=k] {
                            if g.start >= cut_until {
                                new_segs.push(g.clone());
                                continue;
                            }
                            let hi = g.end.min(cut_until);
                            log.sub_seg(g, g.start, hi, tz);
                            cut_secs += (hi - g.start).max(0) as u64;
                            if g.end > cut_until {
                                let mut tail = g.clone();
                                let orig_len = (g.end - g.start).max(1) as f64;
                                let kept_len = (g.end - cut_until) as f64;
                                tail.start = cut_until;
                                tail.bonus = if g.bonus > 0.0 { g.bonus * kept_len / orig_len } else { 0.0 };
                                new_segs.push(tail);
                            }
                        }
                    } else {
                        new_segs.extend(segs[i..=k].iter().cloned());
                    }
                    prev_end = orig_end_of_k;
                    i = k + 1;
                } else {
                    prev_end = segs[i].end;
                    new_segs.push(segs[i].clone());
                    i += 1;
                }
            }
            l.segs = new_segs;
            if cut_secs > 0 {
                if let (Some(first), Some(last)) = (l.segs.first(), l.segs.last()) {
                    l.start = first.start;
                    if l.end > 0 {
                        l.end = last.end;
                    }
                }
            }
            (l, cut_secs)
        };

        let past = std::mem::take(&mut self.past);
        let sess = self.sess.take();
        let mut kept_past = Vec::with_capacity(past.len());
        for l in past {
            let (l, c) = repair_ledger(self, l, tz);
            removed += c;
            if !l.segs.is_empty() {
                kept_past.push(l);
            }
        }
        self.past = kept_past;
        if let Some(l) = sess {
            let (l, c) = repair_ledger(self, l, tz);
            removed += c;
            if !l.segs.is_empty() {
                self.sess = Some(l);
            }
        }

        // Passo 2: fallback per giorni già usciti da `past`
        let bad_days: Vec<String> = self
            .days
            .iter()
            .filter(|(d, &secs)| {
                secs == MAX_RUN as u64
                    && self
                        .what
                        .get(*d)
                        .is_none_or(|m| m.len() == 1 && m.values().next().copied() == Some(MAX_RUN as u64))
            })
            .map(|(d, _)| d.clone())
            .collect();
        for d in bad_days {
            self.days.remove(&d);
            self.pts.remove(&d);
            self.what.remove(&d);
            self.by_exam.remove(&d);
            removed += MAX_RUN as u64;
        }
        removed
    }

    /// Fissa una sola volta il giorno di taglio (`YYYY-MM-DD`) per le euristiche storiche.
    pub fn init_repair_cutoff(&mut self, today: NaiveDate) -> bool {
        if self.repair_cutoff_day.is_empty() {
            self.repair_cutoff_day = today.format("%Y-%m-%d").to_string();
            true
        } else {
            false
        }
    }

    /// Sottrae `MAX_RUN` (6 h) fantasma da `day` sull'attività `act`, mantenendo `pts` proporzionali
    /// e `sum(by_exam[day]) <= new_secs`. Segna `day` come gestito in `suspect_handled`.
    fn subtract_day_phantom(&mut self, day: &str, act: &str) -> u64 {
        if self.suspect_handled.contains(day) {
            return 0;
        }
        let secs = self.days.get(day).copied().unwrap_or(0);
        let cut = MAX_RUN as u64;
        if secs < cut {
            return 0;
        }
        let new_secs = secs - cut;
        if new_secs == 0 {
            self.days.remove(day);
            self.pts.remove(day);
            self.what.remove(day);
            self.by_exam.remove(day);
        } else {
            self.days.insert(day.to_string(), new_secs);
            if let Some(p) = self.pts.get_mut(day) {
                *p = (*p - *p * (cut as f64 / secs as f64)).max(0.0);
            }
            if let Some(m) = self.what.get_mut(day) {
                if let Some(v) = m.get_mut(act) {
                    *v = v.saturating_sub(cut);
                }
                m.retain(|_, v| *v > 0);
                if m.is_empty() {
                    self.what.remove(day);
                }
            }
            if let Some(m) = self.by_exam.get_mut(day) {
                let sum: u64 = m.values().sum();
                if sum > new_secs {
                    if m.get(act).copied().unwrap_or(0) >= cut {
                        if let Some(v) = m.get_mut(act) {
                            *v = v.saturating_sub(cut);
                        }
                    } else {
                        let mut excess = sum - new_secs;
                        while excess > 0 {
                            let Some(max_key) = m
                                .iter()
                                .filter(|(_, &v)| v > 0)
                                .max_by_key(|(k, &v)| (v, k.as_str()))
                                .map(|(k, _)| k.clone())
                            else {
                                break;
                            };
                            if let Some(v) = m.get_mut(&max_key) {
                                let take = (*v).min(excess);
                                *v -= take;
                                excess -= take;
                            }
                        }
                    }
                    m.retain(|_, v| *v > 0);
                    if m.is_empty() {
                        self.by_exam.remove(day);
                    }
                }
            }
        }
        self.suspect_handled.insert(day.to_string());
        cut
    }

    /// Ripara automaticamente un giorno `<= repair_cutoff_day` con un blocco fantasma da `MAX_RUN`
    /// (6 h) quando il dispositivo gemello `other_dev` conferma il residuo reale (`≤ 3 min` e `≤ 5%`).
    pub fn repair_phantom_with_twin(&mut self, other_dev: &str) -> u64 {
        if other_dev.is_empty() || self.repair_cutoff_day.is_empty() {
            return 0;
        }
        let Some(other) = self.others.get(other_dev) else {
            return 0;
        };
        let cut = MAX_RUN as u64;
        let targets: Vec<(String, String)> = self
            .days
            .iter()
            .filter_map(|(day, &mine)| {
                if day.as_str() > self.repair_cutoff_day.as_str() || self.suspect_handled.contains(day) || mine < cut {
                    return None;
                }
                let &theirs = other.days.get(day)?;
                if theirs < 1800 {
                    return None;
                }
                let rem = mine - cut;
                if rem < 1800 {
                    return None;
                }
                let diff = rem.abs_diff(theirs);
                if diff > 180 || diff * 20 > rem.max(theirs) {
                    return None;
                }
                let w = self.what.get(day)?;
                let matches: Vec<&String> = w.iter().filter(|(_, &s)| s >= cut).map(|(k, _)| k).collect();
                if matches.len() == 1 {
                    Some((day.clone(), matches[0].clone()))
                } else {
                    None
                }
            })
            .collect();
        let mut removed = 0u64;
        for (day, act) in targets {
            removed += self.subtract_day_phantom(&day, &act);
        }
        removed
    }

    /// Deduplica storica tra due propri dispositivi per giorni più vecchi di 48 h e `<= sync_day`
    /// (giorno del primo collegamento in `dedup_peers`): interviene solo il dispositivo con ID
    /// maggiore (`other_dev < me`), su giorni quasi identici (`>= 1800 s`, `≤ 3 min` e `≤ 5%`,
    /// non multipli tondi di 5 min).
    pub fn dedup_historical_twin(&mut self, other_dev: &str, me: &str, today: NaiveDate) -> u64 {
        if other_dev.is_empty() || me.is_empty() || !(other_dev < me) {
            return 0;
        }
        let Some(other) = self.others.get(other_dev) else {
            return 0;
        };
        if other.days.is_empty() {
            return 0;
        }
        let sync_day = self
            .dedup_peers
            .entry(other_dev.to_string())
            .or_insert_with(|| today.format("%Y-%m-%d").to_string())
            .clone();
        let cutoff = (today - Duration::days(2)).format("%Y-%m-%d").to_string();
        let dup_days: Vec<(String, u64)> = self
            .days
            .iter()
            .filter_map(|(d, &mine)| {
                if d.as_str() >= cutoff.as_str() || d.as_str() > sync_day.as_str() {
                    return None;
                }
                let theirs = *other.days.get(d)?;
                let diff = mine.abs_diff(theirs);
                if mine >= 1800
                    && theirs >= 1800
                    && diff <= 180
                    && diff * 20 <= mine.max(theirs)
                    && mine % 300 != 0
                    && theirs % 300 != 0
                {
                    Some((d.clone(), mine))
                } else {
                    None
                }
            })
            .collect();
        let mut removed = 0u64;
        for (d, mine) in dup_days {
            self.days.remove(&d);
            self.pts.remove(&d);
            self.what.remove(&d);
            self.by_exam.remove(&d);
            removed += mine;
        }
        removed
    }

    /// Esegue `repair_phantom_with_twin` e `dedup_historical_twin` su tutti i propri altri
    /// dispositivi già autenticati e salvati in `self.others` (da `Sess::Sync`), così la pulizia
    /// avviene subito all'avvio anche se il gemello è spento.
    /// Restituisce `(secondi_rimossi, dedup_peers_aggiornato)`.
    pub fn reconcile_cached_others(&mut self, me: &str, today: NaiveDate) -> (u64, bool) {
        let peers: Vec<String> = self.others.keys().cloned().collect();
        let peers_before = self.dedup_peers.len();
        let mut removed = 0u64;
        for other_dev in peers {
            removed += self.repair_phantom_with_twin(&other_dev);
            // solo gemelli già confermati da un collegamento vero: in cache restano anche dispositivi
            // abbandonati, e un giorno tolto non torna
            if self.dedup_peers.contains_key(&other_dev) {
                removed += self.dedup_historical_twin(&other_dev, me, today);
            }
        }
        (removed, self.dedup_peers.len() != peers_before)
    }

    /// Giorni sospetti (singolo dispositivo, fuori da `past`/`sess`) con una sola attività da
    /// `6 h..=6 h 2 min` (esatta o non multiplo di 5 min), da mostrare all'utente per conferma.
    pub fn suspect_phantom_days<Tz: TimeZone>(&self, tz: &Tz) -> Vec<(String, String, u64)> {
        if self.repair_cutoff_day.is_empty() {
            return Vec::new();
        }
        let mut covered_days: BTreeSet<String> = BTreeSet::new();
        for l in self.past.iter().chain(self.sess.iter()) {
            for seg in &l.segs {
                covered_days.insert(Clock::new(seg.start, tz).today.format("%Y-%m-%d").to_string());
                covered_days.insert(Clock::new(seg.end.saturating_sub(1), tz).today.format("%Y-%m-%d").to_string());
            }
        }
        let cut = MAX_RUN as u64;
        let mut out = Vec::new();
        for (d, &day_secs) in self.days.iter().rev() {
            if d.as_str() > self.repair_cutoff_day.as_str()
                || self.suspect_handled.contains(d)
                || covered_days.contains(d)
                || day_secs < cut
            {
                continue;
            }
            let Some(w) = self.what.get(d) else { continue };
            let matches: Vec<(&String, u64)> = w
                .iter()
                .filter_map(|(k, &s)| {
                    if (cut..=cut + 120).contains(&s) && (s == cut || s % 300 != 0) {
                        Some((k, s))
                    } else {
                        None
                    }
                })
                .collect();
            if matches.len() == 1 {
                out.push((d.clone(), matches[0].0.clone(), matches[0].1));
            }
        }
        out
    }

    /// Applica la rimozione di `MAX_RUN` (6 h) ai giorni sospetti confermati dall'utente.
    pub fn apply_suspect_phantom(&mut self, days: &[(String, String)]) -> u64 {
        let mut removed = 0u64;
        for (d, act) in days {
            removed += self.subtract_day_phantom(d, act);
        }
        removed
    }

    /// Segna come scartati (da tenere invariati) i giorni sospetti rifiutati dall'utente.
    pub fn dismiss_suspect_phantom(&mut self, days: &[String]) {
        for d in days {
            self.suspect_handled.insert(d.clone());
        }
    }

    /// Toglie dal registro la parte del tratto `g` che cade in `from..to` (tempo, punti,
    /// attività e la sua parte di bonus), divisa alle mezzanotti come è stata aggiunta.
    fn sub_seg<Tz: TimeZone>(&mut self, g: &StudySeg, from: i64, to: i64, tz: &Tz) {
        let (a, b) = (g.start.max(from), g.end.min(to));
        if b <= a {
            return;
        }
        self.exam_span(a, b, &g.exam, false, tz);
        let mut cur = a;
        while cur < b {
            let day = Clock::new(cur, tz).today;
            let next = midnight(tz, day + Duration::days(1));
            let stop = if next > cur { b.min(next) } else { b };
            let key = day.format("%Y-%m-%d").to_string();
            let secs = (stop - cur) as u64;
            if let Some(x) = self.days.get_mut(&key) {
                *x = x.saturating_sub(secs);
                if *x == 0 {
                    self.days.remove(&key);
                }
            }
            if let Some(x) = self.pts.get_mut(&key) {
                *x -= secs as f64 * g.mult;
                if x.abs() < 1e-6 {
                    *x = 0.0;
                    // un giorno toccato solo da questo tratto (passata la mezzanotte) sparisce
                    if !self.days.contains_key(&key) {
                        self.pts.remove(&key);
                    }
                }
            }
            if let Some(m) = self.what.get_mut(&key) {
                if let Some(v) = m.get_mut(&g.what) {
                    *v = v.saturating_sub(secs);
                }
                m.retain(|_, v| *v > 0);
                if m.is_empty() {
                    self.what.remove(&key);
                }
            }
            cur = stop;
        }
        if g.bonus > 0.0 {
            if let Some(f) = self.focus.as_mut() {
                f.bonus = (f.bonus - g.bonus * (b - a) as f64 / (g.end - g.start) as f64).max(0.0);
            }
        }
    }

    /// La sessione aperta, iniziata a `start`, cede a quella di un altro proprio dispositivo: si
    /// toglie dal registro esattamente quanto ha aggiunto (pit stop e cambi di moltiplicatore
    /// compresi). `false` (e niente tolto) se non c'è il suo registro (sessione aperta da una
    /// versione precedente, o un'altra sessione).
    pub fn sess_undo<Tz: TimeZone>(&mut self, start: i64, tz: &Tz) -> bool {
        if self.sess.as_ref().is_none_or(|l| l.start != start) {
            return false;
        }
        let Some(l) = self.sess.take() else { return false };
        for g in &l.segs {
            self.sub_seg(g, g.start, g.end, tz);
        }
        true
    }

    /// Secondi in pista dell'ultima sessione chiusa, se è quella iniziata a `start`.
    pub fn last_secs(&self, start: i64) -> Option<u64> {
        let l = self.past.last().filter(|l| l.start == start)?;
        Some(l.segs.iter().map(|g| (g.end - g.start) as u64).sum())
    }

    /// «Hai studiato tutto il tempo?»: dell'ultima sessione chiusa (iniziata a `start`) restano i
    /// primi `keep` secondi in pista. Restituisce quelli tolti.
    pub fn trim_last<Tz: TimeZone>(&mut self, start: i64, keep: u64, tz: &Tz) -> u64 {
        if self.past.last().is_none_or(|l| l.start != start) {
            return 0;
        }
        let Some(mut l) = self.past.pop() else { return 0 };
        let (mut left, mut cut) = (keep as i64, 0);
        for g in std::mem::take(&mut l.segs) {
            let len = g.end - g.start;
            let stay = len.min(left);
            left -= stay;
            if stay < len {
                self.sub_seg(&g, g.start + stay, g.end, tz);
                cut += (len - stay) as u64;
            }
            if stay > 0 {
                let bonus = g.bonus * stay as f64 / len as f64;
                l.end = g.start + stay;
                l.segs.push(StudySeg { end: g.start + stay, bonus, ..g });
            }
        }
        if !l.segs.is_empty() {
            self.past.push(l);
        }
        cut
    }

    /// Un altro proprio dispositivo (`dev`; questo è `me`) ha avuto una sessione `o_start..o_end`:
    /// dove le nostre sessioni (finite o aperta) sono iniziate dopo la sua e si sovrappongono, il
    /// tempo in comune conta una volta sola e lo tiene lei. Lo si toglie da qui, tratto per
    /// tratto, e i tratti tolti spariscono dalle nostre sessioni (rifarlo non toglie altro).
    /// Restituisce i secondi tolti.
    pub fn overlap_undo<Tz: TimeZone>(&mut self, dev: &str, me: &str, o_start: i64, o_end: i64, tz: &Tz) -> u64 {
        if o_end <= o_start || o_start <= 0 || dev.is_empty() || dev == me {
            return 0;
        }
        let later = |l: &SessLedger| o_start < l.start || (o_start == l.start && dev < me);
        let mut cut: Vec<StudySeg> = Vec::new();
        for l in self.past.iter_mut().chain(self.sess.iter_mut()) {
            if !later(l) {
                continue;
            }
            let mut keep = Vec::with_capacity(l.segs.len());
            for g in l.segs.drain(..) {
                let (a, b) = (g.start.max(o_start), g.end.min(o_end));
                if b <= a {
                    keep.push(g);
                    continue;
                }
                let part = |x: i64, y: i64| StudySeg {
                    start: x,
                    end: y,
                    bonus: g.bonus * (y - x) as f64 / (g.end - g.start) as f64,
                    ..g.clone()
                };
                if g.start < a {
                    keep.push(part(g.start, a));
                }
                if b < g.end {
                    keep.push(part(b, g.end));
                }
                cut.push(part(a, b));
            }
            keep.sort_by_key(|g| g.start);
            l.segs = keep;
        }
        let mut secs = 0;
        for g in &cut {
            // il bonus è già la sua parte: il tratto intero va tolto
            self.sub_seg(g, g.start, g.end, tz);
            secs += (g.end - g.start) as u64;
        }
        secs
    }

    /// La parte dei numeri di oggi, settimana, mese e in tutto dovuta alla sessione aperta.
    pub fn sess_part(&self, c: &Clock) -> Option<SessPart> {
        let l = self.sess.as_ref()?;
        let mut p = SessPart::default();
        for g in &l.segs {
            let s = [part(g.start, g.end, c.day0), part(g.start, g.end, c.week0), part(g.start, g.end, c.month0)];
            for (i, x) in s.iter().enumerate() {
                p.secs[i] += x;
                p.pts[i] += *x as f64 * g.mult;
            }
            p.secs[3] += (g.end - g.start) as u64;
            p.pts[3] += (g.end - g.start) as f64 * g.mult;
        }
        Some(p)
    }

    /// Toglie il tratto `start..end` già registrato (tempo e punti con moltiplicatore `mult`),
    /// diviso alle mezzanotti come [`StudyLog::add_span`]: serve quando due propri dispositivi
    /// hanno studiato insieme per un momento e quello partito dopo cede (una sola sessione conta).
    pub fn sub_span<Tz: TimeZone>(&mut self, start: i64, end: i64, mult: f64, tz: &Tz) {
        let mut cur = start;
        while cur < end {
            let day = Clock::new(cur, tz).today;
            let next = midnight(tz, day + Duration::days(1));
            let stop = if next > cur { end.min(next) } else { end };
            let key = day.format("%Y-%m-%d").to_string();
            let secs = (stop - cur) as u64;
            if let Some(v) = self.days.get_mut(&key) {
                *v = v.saturating_sub(secs);
            }
            if let Some(p) = self.pts.get_mut(&key) {
                // non oltre lo zero, ma un giorno già negativo (taglio di una concentrazione
                // interrotta qui, punti sull'altro dispositivo) continua a scendere
                *p = if *p >= 0.0 { (*p - secs as f64 * mult).max(0.0) } else { *p - secs as f64 * mult };
            }
            if let Some(m) = self.what.get_mut(&key) {
                // dall'attività più lunga del giorno (dove è finito il tratto in corso)
                if let Some((_, v)) = m.iter_mut().max_by_key(|(_, v)| **v) {
                    *v = v.saturating_sub(secs);
                }
                m.retain(|_, v| *v > 0);
                if m.is_empty() {
                    self.what.remove(&key);
                }
            }
            if let Some(m) = self.by_exam.get_mut(&key) {
                // qui l'esame non si sa: solo quanto serve perché la somma non superi il giorno
                let mut extra =
                    m.values().sum::<u64>().saturating_sub(self.days.get(&key).copied().unwrap_or_default());
                while extra > 0 {
                    let Some((_, v)) = m.iter_mut().max_by_key(|(_, v)| **v).filter(|(_, v)| **v > 0) else { break };
                    let cut = extra.min(*v);
                    *v -= cut;
                    extra -= cut;
                }
                m.retain(|_, v| *v > 0);
                if m.is_empty() {
                    self.by_exam.remove(&key);
                }
            }
            cur = stop;
        }
    }

    /// Concentrazione avviata: blocco da `start` a `until`, con `total` punti in tutto.
    pub fn focus_begin(&mut self, start: i64, until: i64, total: f64) {
        let seen = self.others.values().map(|o| o.focus_broken).max().unwrap_or(0).max(self.focus_broken);
        self.focus = Some(FocusBlock { start, until, pts0: total, alive: start, seen, ..Default::default() });
    }

    /// Punti del bonus della concentrazione appena aggiunti (finché non c'è la bandiera gialla).
    pub fn focus_bonus(&mut self, pts: f64) {
        if let Some(b) = self.focus.as_mut().filter(|b| b.stop == 0) {
            b.bonus += pts.max(0.0);
        }
    }

    /// «Termina» (`studying` falso) o rientro in pista con il blocco attivo: bandiera gialla e
    /// rientro. Solo quando lo sceglie chi studia: la sessione che si chiude da sola (ceduta a un
    /// altro proprio dispositivo, aggiornamento dell'app) non passa di qui.
    pub fn focus_session(&mut self, now: i64, studying: bool) {
        let Some(b) = self.focus.as_mut().filter(|b| now < b.until) else { return };
        if !studying && b.stop == 0 && !b.done_at(now) {
            b.stop = now;
        } else if studying && b.stop > 0 {
            b.resumed = true;
        }
    }

    /// Il blocco è ancora attivo a `now`: lo si annota (al più ogni 30 s). `true` se è cambiato.
    /// Segna la versione dell'app che tiene il blocco attivo; vero se è cambiata.
    pub fn focus_stamp(&mut self, app: &str) -> bool {
        match &mut self.focus {
            Some(b) if b.app != app => {
                // le versioni prima chiudevano la sessione per aggiornarsi e la segnavano come un
                // «Termina»: se l'app si è spenta entro 3 minuti da lì, la bandiera si toglie
                if b.stop > 0 && b.alive - b.stop < 180 {
                    b.stop = 0;
                }
                b.app = app.to_string();
                true
            }
            _ => false,
        }
    }

    /// Blocco spento prima della fine mentre l'app veniva aggiornata: l'ultima volta che era
    /// attivo lo teneva un'altra versione. Non è una rottura: va fatto ripartire.
    pub fn focus_cut_by_update(&self, now: i64, app: &str) -> bool {
        self.focus.as_ref().is_some_and(|b| now < b.until - 30 && b.app != app)
    }

    pub fn focus_alive(&mut self, now: i64) -> bool {
        match &mut self.focus {
            Some(b) if now - b.alive >= 30 => {
                b.alive = now;
                true
            }
            _ => false,
        }
    }

    /// Il blocco è arrivato alla fine (o è finito con «Termina» dopo la scadenza). Con la
    /// bandiera gialla e senza rientro in pista, il bonus dei punti fatti nel blocco vale solo
    /// per la parte di blocco fatta (un terzo del blocco: un terzo del bonus); i punti tolti
    /// (restituiti) escono dal giorno `now`.
    pub fn focus_done<Tz: TimeZone>(&mut self, now: i64, tz: &Tz) -> f64 {
        let Some(b) = self.focus.take() else { return 0.0 };
        if !b.quit_early() || b.resumed {
            return 0.0;
        }
        let span = (b.until - b.start).max(1) as f64;
        let done = ((b.stop - b.start) as f64 / span).clamp(0.0, 1.0);
        let lost = (b.bonus * (1.0 - done)).round();
        self.take_points(lost, b.start, now, tz).values().sum()
    }

    /// Toglie fino a `lost` punti dai giorni da quello di `from` a quello di `now` (prima il più
    /// recente), ognuno al più fino al totale di quel giorno di tutti i propri dispositivi; li
    /// scrive su questo (anche sotto zero: sommati agli altri tornano giusti). Quanto per giorno.
    fn take_points<Tz: TimeZone>(&mut self, lost: f64, from: i64, now: i64, tz: &Tz) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        if lost.is_nan() || lost <= 0.0 {
            return out;
        }
        let all = self.combined().pts;
        let first = Clock::new(from.min(now), tz).today;
        let mut day = Clock::new(now, tz).today;
        let mut left = lost;
        for _ in 0..8 {
            let key = day.format("%Y-%m-%d").to_string();
            let take = left.min(all.get(&key).copied().unwrap_or(0.0).max(0.0));
            if take > 0.0 {
                *self.pts.entry(key.clone()).or_default() -= take;
                out.insert(key, take);
                left -= take;
            }
            if left <= 0.0 || day <= first {
                break;
            }
            day = day.pred_opt().unwrap_or(day);
        }
        out
    }

    /// Lo stesso blocco rotto su due propri dispositivi prima che si sentissero: il taglio vale
    /// una volta sola. Restituisce il suo chi ha rotto per secondo (qui, se un altro aveva rotto
    /// prima, dentro lo stesso blocco).
    fn settle_double_break(&mut self) {
        if self.focus_cut.is_empty() {
            return;
        }
        let mine = self.focus_broken;
        let start = self.focus_cut_start;
        if self.others.values().any(|o| o.focus_broken >= start && o.focus_broken < mine) {
            for (d, v) in std::mem::take(&mut self.focus_cut) {
                *self.pts.entry(d).or_default() += v;
            }
        }
    }

    /// Il blocco non è più attivo prima della sua fine (app chiusa a forza, permessi tolti, dati
    /// cancellati…): malus. I punti persi (vedi [`break_penalty`]) si tolgono da quelli del
    /// giorno, e per [`DEBUFF_SECS`] il moltiplicatore vale [`DEBUFF_MULT`]. Si considera rotto
    /// all'ultimo istante in cui lo si è visto attivo. Restituisce i punti tolti.
    pub fn focus_break<Tz: TimeZone>(&mut self, now: i64, total: f64, tz: &Tz) -> f64 {
        let Some(b) = self.focus.take() else { return 0.0 };
        // (con l'orologio tornato indietro `now` può essere prima dell'inizio: niente clamp che va in panico)
        let at = b.alive.max(b.start).min(now);
        if at >= b.until {
            return 0.0;
        }
        let lost = break_penalty(&b, at, total);
        // i punti del blocco possono stare su un altro proprio dispositivo (concentrazione unita a
        // quella di là) e su ieri (blocco a cavallo della mezzanotte): vedi `take_points`
        let cut = self.take_points(lost, b.start, now, tz);
        let lost = cut.values().sum();
        self.focus_cut = cut;
        self.focus_cut_start = b.start;
        self.debuff_until = self.debuff_until.max(now + DEBUFF_SECS);
        self.focus_broken = now;
        lost
    }

    /// Concentrazione rotta a forza su un altro proprio dispositivo mentre qui c'è lo stesso
    /// blocco (unito a quello, o quello unito a questo): quando. Il malus l'ha già messo lui.
    pub fn focus_broken_elsewhere(&self) -> Option<i64> {
        let at = self.others.values().map(|o| o.focus_broken).max().unwrap_or(0);
        let b = self.focus.as_ref()?;
        // un minuto di tolleranza per gli orologi sfasati, ma mai una rottura già vista all'avvio
        (at > self.focus_broken && at > b.seen && at >= b.start - 60 && at < b.until).then_some(at)
    }

    /// Segue la rottura avvenuta su un altro proprio dispositivo: il blocco qui finisce senza
    /// un secondo malus.
    pub fn focus_follow_break(&mut self, at: i64) {
        self.focus = None;
        self.focus_broken = self.focus_broken.max(at);
    }

    /// Punti di oggi, della settimana, del mese e in tutto (al giorno `day`).
    pub fn points(&self, day: NaiveDate) -> [f64; 4] {
        let get = |d: NaiveDate| self.pts.get(&d.format("%Y-%m-%d").to_string()).copied().unwrap_or(0.0);
        let m = monday(day);
        let week = (0..7).map(|i| m + Duration::days(i)).filter(|d| *d <= day).map(get).sum();
        let first = day.with_day(1).unwrap_or(day).format("%Y-%m-%d").to_string();
        let month = self.pts.range(first..=day.format("%Y-%m-%d").to_string()).map(|(_, v)| v).sum();
        [get(day), week, month, self.pts.values().sum()]
    }

    /// Su cosa si è studiato il giorno `day` (le attività più lunghe).
    pub fn what(&self, day: NaiveDate) -> Vec<(String, u32)> {
        self.what.get(&day.format("%Y-%m-%d").to_string()).map(top).unwrap_or_default()
    }

    pub fn month(&self, day: NaiveDate) -> u64 {
        let first = day.with_day(1).unwrap_or(day).format("%Y-%m-%d").to_string();
        let last = day.format("%Y-%m-%d").to_string();
        self.days.range(first..=last).map(|(_, v)| v).sum()
    }

    /// Gli ultimi [`HIST_DAYS`] giorni fino a `day` (`[0]` = `day`).
    pub fn hist(&self, day: NaiveDate) -> Vec<u32> {
        (0..HIST_DAYS as i64).map(|i| self.day(day - Duration::days(i)).min(u32::MAX as u64) as u32).collect()
    }

    pub fn day(&self, day: NaiveDate) -> u64 {
        self.days.get(&day.format("%Y-%m-%d").to_string()).copied().unwrap_or(0)
    }

    pub fn week(&self, day: NaiveDate) -> u64 {
        let m = monday(day);
        (0..7).map(|i| self.day(m + Duration::days(i))).sum()
    }

    pub fn total(&self) -> u64 {
        self.days.values().sum()
    }
}

/// Lo stato da mandare: i numeri del registro più il tratto in corso (iniziato a `since`),
/// diviso esattamente tra oggi, settimana e mese. Con `hist` anche la mappa di calore.
#[allow(clippy::too_many_arguments)]
pub fn my_status(
    name: &str,
    color: u32,
    state: State,
    log: &StudyLog,
    since: Option<i64>,
    c: &Clock,
    hist: bool,
    score: crate::score::Score,
) -> Status {
    let (now, today) = (c.now, c.today);
    let start = since.map(|t| t.clamp(now - MAX_RUN, now)).unwrap_or(now);
    let t = log.day(today) + part(start, now, c.day0);
    let base = log.points(today);
    let m = if state == State::Studying { score.mult } else { 1.0 };
    let pts = [
        base[0] + part(start, now, c.day0) as f64 * m,
        base[1] + part(start, now, c.week0) as f64 * m,
        base[2] + part(start, now, c.month0) as f64 * m,
        base[3] + (now - start) as f64 * m,
    ];
    Status {
        name: name.to_string(),
        color,
        state,
        today: t,
        week: log.week(today) + part(start, now, c.week0),
        month: log.month(today) + part(start, now, c.month0),
        total: log.total() + (now - start) as u64,
        day: today.format("%Y-%m-%d").to_string(),
        at: now,
        pits: log.pits(today),
        pts,
        mult: if state == State::Studying { score.mult as f32 } else { 1.0 },
        fx: if state == State::Studying { score.fx } else { 0 },
        level: score.level,
        plan: if state == State::Studying { score.plan } else { 0.0 },
        hist: hist.then(|| {
            let mut h = log.hist(today);
            h[0] = t.min(u32::MAX as u64) as u32;
            let what = (0..WHAT_DAYS as i64).map(|i| log.what(today - Duration::days(i))).collect();
            let day_pts = |d: NaiveDate| log.pts.get(&d.format("%Y-%m-%d").to_string()).copied().unwrap_or(0.0);
            let mut raw: Vec<f64> = (0..HIST_DAYS as i64).map(|i| day_pts(today - Duration::days(i)).round()).collect();
            raw[0] = pts[0].round();
            let p: Vec<u32> = raw.iter().map(|x| x.clamp(0.0, u32::MAX as f64) as u32).collect();
            // giorni sotto zero (taglio scritto qui, punti sull'altro dispositivo): a parte
            let neg: Vec<u32> = if raw.iter().any(|x| *x < 0.0) {
                raw.iter().map(|x| (-x).clamp(0.0, u32::MAX as f64) as u32).collect()
            } else {
                vec![]
            };
            Hist { day: today.format("%Y-%m-%d").to_string(), secs: h, what, pts: p, neg }
        }),
        // la parte dovuta alla sessione: i suoi tratti più quello in corso (come qui sopra)
        sess: (state != State::Idle).then(|| log.sess_part(c)).flatten().map(|mut p| {
            for i in 0..4 {
                p.pts[i] += pts[i] - base[i];
            }
            p.secs[0] += part(start, now, c.day0);
            p.secs[1] += part(start, now, c.week0);
            p.secs[2] += part(start, now, c.month0);
            p.secs[3] += (now - start) as u64;
            p
        }),
        ..Default::default()
    }
}

/// Classifica: per oggi, per la settimana o in totale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    Week,
    Month,
    Total,
}

/// Numeri di uno stato portati all'istante `to` (oggi, settimana, mese, totale secondo `c`):
/// chi sta studiando continua a contare, e il tratto in corso si divide esattamente alla
/// mezzanotte, al lunedì alle 00:00 e al primo del mese alle 00:00. I numeri di un giorno, una
/// settimana o un mese ormai passati non contano più.
fn advance(s: &Status, to: i64, c: &Clock) -> (u64, u64, u64, u64) {
    let extra = if s.state == State::Studying { (to - s.at).clamp(0, MAX_RUN) } else { 0 };
    let start = to - extra;
    let day = NaiveDate::parse_from_str(&s.day, "%Y-%m-%d").ok();
    let bt = if day == Some(c.today) { s.today } else { 0 };
    let bw = if day.map(monday) == Some(monday(c.today)) { s.week } else { 0 };
    let bm = if day.is_some_and(|d| same_month(d, c.today)) { s.month } else { 0 };
    // numeri da un altro dispositivo: mai un overflow
    (
        bt.saturating_add(part(start, to, c.day0)),
        bw.saturating_add(part(start, to, c.week0)),
        bm.saturating_add(part(start, to, c.month0)),
        s.total.saturating_add(extra as u64),
    )
}

/// Moltiplicatore di uno stato (le versioni senza punteggio contano ×1).
fn mult_of(s: &Status) -> f64 {
    // lo stato viene da un altro dispositivo: mai oltre il tetto (né infinito o NaN)
    let m = s.mult as f64;
    if m.is_finite() && m > 0.0 {
        m.min(crate::score::CAP)
    } else {
        1.0
    }
}

/// Punti di uno stato portati all'istante `to` (oggi, settimana, mese, totale), con gli stessi
/// confini esatti di [`advance`]: il tratto in corso vale il moltiplicatore per i secondi.
fn advance_pts(s: &Status, to: i64, c: &Clock) -> [f64; 4] {
    let extra = if s.state == State::Studying { (to - s.at).clamp(0, MAX_RUN) } else { 0 };
    let start = to - extra;
    let m = mult_of(s);
    // versioni senza punteggio: un punto al secondo
    let base = if s.mult == 0.0 { [s.today as f64, s.week as f64, s.month as f64, s.total as f64] } else { s.pts };
    let day = NaiveDate::parse_from_str(&s.day, "%Y-%m-%d").ok();
    let bt = if day == Some(c.today) { base[0] } else { 0.0 };
    let bw = if day.map(monday) == Some(monday(c.today)) { base[1] } else { 0.0 };
    let bm = if day.is_some_and(|d| same_month(d, c.today)) { base[2] } else { 0.0 };
    [
        bt + part(start, to, c.day0) as f64 * m,
        bw + part(start, to, c.week0) as f64 * m,
        bm + part(start, to, c.month0) as f64 * m,
        base[3] + extra as f64 * m,
    ]
}

/// Punti di uno stato adesso: (oggi, settimana, mese, totale).
pub fn live_pts(s: &Status, c: &Clock) -> [f64; 4] {
    advance_pts(s, c.now, c)
}

/// Numeri di uno stato adesso: (oggi, settimana, mese, totale) in secondi.
pub fn live(s: &Status, c: &Clock) -> (u64, u64, u64, u64) {
    advance(s, c.now, c)
}

pub fn value(s: &Status, c: &Clock, p: Period) -> u64 {
    let (t, w, m, tot) = live(s, c);
    match p {
        Period::Today => t,
        Period::Week => w,
        Period::Month => m,
        Period::Total => tot,
    }
}

/// Punti nel periodo `p` (la classifica è per punti).
pub fn points(s: &Status, c: &Clock, p: Period) -> f64 {
    live_pts(s, c)[match p {
        Period::Today => 0,
        Period::Week => 1,
        Period::Month => 2,
        Period::Total => 3,
    }]
}

/// Ordine della classifica: (id, stato) dal primo all'ultimo (al secondo).
pub fn standings<'a>(
    members: impl Iterator<Item = (&'a str, &'a Status)>,
    c: &Clock,
    p: Period,
) -> Vec<(&'a str, &'a Status)> {
    let mut v: Vec<(&str, &Status)> = members.collect();
    v.sort_by(|a, b| {
        points(b.1, c, p)
            .total_cmp(&points(a.1, c, p))
            .then(value(b.1, c, p).cmp(&value(a.1, c, p)))
            .then(a.1.name.cmp(&b.1.name))
    });
    v
}

/// Classifica del giorno di `i` giorni fa: (id, stato, punti, secondi) dal primo all'ultimo.
/// Oggi vale come la classifica in gara (con il tratto in corso); i giorni passati vengono dalla
/// mappa di calore che ogni membro manda. Chi non l'ha mai mandata resta fuori.
pub fn day_standings<'a>(
    members: impl Iterator<Item = (&'a str, &'a Status)>,
    c: &Clock,
    i: usize,
) -> Vec<(&'a str, &'a Status, f64, u64)> {
    let mut v: Vec<(&str, &Status, f64, u64)> = members
        .filter_map(|(id, s)| {
            if i == 0 {
                return Some((id, s, points(s, c, Period::Today), value(s, c, Period::Today)));
            }
            let h = s.hist.as_ref()?;
            let secs = h.on(c.today).get(i).copied().unwrap_or(0) as u64;
            let pts = h.pts_signed(c.today).get(i).copied().unwrap_or(0).max(0) as f64;
            Some((id, s, pts, secs))
        })
        .collect();
    v.sort_by(|a, b| b.2.total_cmp(&a.2).then(b.3.cmp(&a.3)).then(a.1.name.cmp(&b.1.name)));
    // l'ordine viene dai punti veri; mostrati, sotto zero non si va
    for x in &mut v {
        x.2 = x.2.max(0.0);
    }
    v
}

/// Durata con ore, minuti e secondi («1 h 02 min 05 s», «4 min 09 s», «12 s»).
pub fn fmt_secs(s: u64) -> String {
    let (h, m, x) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h} h {m:02} min {x:02} s")
    } else if m > 0 {
        format!("{m} min {x:02} s")
    } else {
        format!("{x} s")
    }
}

// ---------- circuito ----------

/// Un circuito: forma chiusa disegnata con curve di Bézier (dal punto di partenza, a metà del
/// rettilineo in basso, verso destra; l'esterno della pista resta alla destra di chi corre).
#[derive(Debug, Clone, PartialEq)]
pub struct Circuit {
    pub name: &'static str,
    /// larghezza / altezza
    pub aspect: f64,
    /// comandi SVG nel riquadro 0..1000 × 0..1000 (da stirare su larghezza × altezza)
    pub commands: String,
    /// centro del paddock, sotto il circuito (0..1 in larghezza e altezza)
    pub paddock: (f64, f64),
}

/// Centro del paddock (chi non è in gara): sotto il circuito, centrato, oltre le piazzole dei
/// pit stop del rettilineo in basso (0..1 in larghezza e altezza del circuito).
pub const PADDOCK: (f64, f64) = (0.5, 1.42);

/// Un meccanico al pit stop, nelle coordinate della monoposto (36 × 20 px, muso verso +x;
/// +y è il lato esterno, lontano dalla pista): angolo in alto a sinistra della figura (16 px),
/// rotazione in gradi (verso la macchina).
#[derive(Debug, Clone, PartialEq)]
pub struct CrewSpot {
    pub x: f64,
    pub y: f64,
    pub rot: f64,
    /// ha l'avvitatore
    pub tool: bool,
    /// toglie e rimette una gomma
    pub tire: bool,
    /// tiene il cartello (capo meccanico)
    pub sign: bool,
    /// lavora in controtempo rispetto agli altri
    pub alt: bool,
}

/// La squadra di un pit stop: da 3 a 7 meccanici in posti a caso attorno alla macchina, tutti
/// sul lato esterno o alle estremità. Lo stesso `seed` (membro + inizio della sosta) dà sempre
/// la stessa squadra, così non cambia a ogni aggiornamento.
pub fn pit_crew(seed: u64) -> Vec<CrewSpot> {
    // splitmix64 per mescolare il seme, poi xorshift
    let mut x = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    x |= 1;
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    // (x, y, rotazione, avvitatore, gomma, cartello)
    let slots: [(f64, f64, f64, bool, bool, bool); 9] = [
        (0.0, 19.0, -90.0, true, true, false),   // gomma posteriore esterna
        (17.0, 19.0, -90.0, true, true, false),  // gomma anteriore esterna
        (36.0, 2.0, 180.0, false, false, false), // crick anteriore
        (-16.0, 2.0, 0.0, false, false, false),  // crick posteriore
        (31.0, 15.0, -135.0, true, false, false),
        (-11.0, 15.0, -45.0, true, false, false),
        (8.0, 21.0, -90.0, true, false, false),
        (26.0, 22.0, -90.0, false, false, true), // capo meccanico con il cartello
        (-8.0, 22.0, -60.0, false, false, false),
    ];
    let n = 3 + (rnd() * 5.0) as usize; // 3..=7
    let mut idx: Vec<usize> = (0..slots.len()).collect();
    for i in (1..idx.len()).rev() {
        let j = (rnd() * (i + 1) as f64) as usize;
        idx.swap(i, j);
    }
    idx.truncate(n.min(slots.len()));
    idx.sort();
    idx.iter()
        .enumerate()
        .map(|(k, &i)| {
            let (sx, sy, r, tool, tire, sign) = slots[i];
            CrewSpot {
                x: sx + (rnd() - 0.5) * 3.0,
                // mai verso la pista: si sposta solo in fuori
                y: sy + rnd() * 2.0,
                rot: r + (rnd() - 0.5) * 24.0,
                tool,
                tire,
                sign,
                alt: k % 2 == 1,
            }
        })
        .collect()
}

/// Punti di controllo dei circuiti (unità: altezza = 1), percorsi in senso antiorario sullo
/// schermo partendo dal rettilineo in basso.
const LAYOUTS: &[(&str, &[(f64, f64)])] = &[
    (
        "Ovale",
        &[
            (1.2, 1.0),
            (1.9, 1.0),
            (2.3, 0.85),
            (2.4, 0.5),
            (2.3, 0.15),
            (1.9, 0.0),
            (1.2, 0.0),
            (0.5, 0.0),
            (0.1, 0.15),
            (0.0, 0.5),
            (0.1, 0.85),
            (0.5, 1.0),
        ],
    ),
    (
        "Fagiolo",
        &[
            (1.2, 1.0),
            (2.0, 0.97),
            (2.45, 0.55),
            (2.15, 0.05),
            (1.65, 0.1),
            (1.2, 0.38),
            (0.75, 0.1),
            (0.3, 0.05),
            (0.0, 0.5),
            (0.4, 0.97),
        ],
    ),
    (
        "Collina",
        &[
            (1.0, 1.0),
            (2.0, 1.0),
            (2.45, 0.85),
            (2.2, 0.45),
            (1.5, 0.05),
            (1.0, 0.0),
            (0.6, 0.3),
            (0.15, 0.75),
            (0.4, 1.0),
        ],
    ),
    (
        "Chicane",
        &[
            (1.2, 1.0),
            (2.0, 1.0),
            (2.4, 0.72),
            (2.2, 0.4),
            (1.85, 0.35),
            (1.65, 0.05),
            (1.0, 0.0),
            (0.65, 0.3),
            (0.3, 0.2),
            (0.0, 0.55),
            (0.35, 1.0),
        ],
    ),
    (
        "Lago",
        &[
            (1.2, 1.0),
            (2.3, 1.0),
            (2.7, 0.75),
            (2.45, 0.45),
            (2.05, 0.52),
            (1.8, 0.3),
            (1.6, 0.06),
            (1.2, 0.0),
            (0.95, 0.28),
            (0.55, 0.02),
            (0.1, 0.12),
            (0.0, 0.6),
            (0.35, 0.98),
        ],
    ),
    (
        "Gran Premio",
        &[
            (1.4, 1.0),
            (2.6, 1.0),
            (3.0, 0.8),
            (2.85, 0.45),
            (2.4, 0.5),
            (2.15, 0.25),
            (2.0, 0.04),
            (1.6, 0.0),
            (1.35, 0.3),
            (1.0, 0.3),
            (0.75, 0.0),
            (0.2, 0.05),
            (0.0, 0.45),
            (0.3, 0.6),
            (0.3, 0.88),
            (0.7, 1.0),
        ],
    ),
    (
        "Tornanti",
        &[
            (1.2, 1.0),
            (2.3, 1.0),
            (2.65, 0.85),
            (2.3, 0.7),
            (1.6, 0.7),
            (1.3, 0.55),
            (1.6, 0.4),
            (2.3, 0.4),
            (2.65, 0.25),
            (2.3, 0.1),
            (1.0, 0.05),
            (0.3, 0.1),
            (0.05, 0.55),
            (0.3, 0.97),
        ],
    ),
    (
        "Corona",
        &[
            (1.3, 1.0),
            (2.3, 1.0),
            (2.6, 0.8),
            (2.75, 0.05),
            (2.35, 0.5),
            (2.0, 0.15),
            (1.7, 0.5),
            (1.3, 0.0),
            (0.9, 0.5),
            (0.6, 0.15),
            (0.25, 0.5),
            (-0.15, 0.05),
            (0.0, 0.8),
            (0.3, 1.0),
        ],
    ),
    (
        "Stivale",
        &[
            (2.5, 1.0),
            (2.78, 0.96),
            (2.75, 0.8),
            (2.6, 0.6),
            (2.85, 0.55),
            (3.1, 0.47),
            (3.02, 0.3),
            (2.7, 0.3),
            (2.3, 0.3),
            (2.05, 0.26),
            (1.92, 0.1),
            (1.72, 0.2),
            (1.45, 0.3),
            (1.1, 0.3),
            (0.9, 0.12),
            (0.62, 0.0),
            (0.3, 0.03),
            (0.05, 0.2),
            (0.0, 0.5),
            (0.15, 0.75),
            (0.45, 0.7),
            (0.9, 0.68),
            (1.4, 0.7),
            (1.85, 0.73),
            (2.15, 0.8),
            (2.3, 0.92),
        ],
    ),
    (
        "Brontosauro",
        &[
            (0.95, 1.0),
            (1.22, 0.98),
            (1.24, 0.78),
            (1.5, 0.74),
            (1.76, 0.78),
            (1.8, 0.98),
            (2.08, 1.0),
            (2.1, 0.76),
            (2.3, 0.58),
            (2.45, 0.35),
            (2.58, 0.17),
            (2.82, 0.15),
            (2.9, 0.05),
            (2.65, 0.0),
            (2.36, 0.1),
            (2.14, 0.3),
            (1.92, 0.34),
            (1.55, 0.18),
            (1.15, 0.22),
            (0.75, 0.34),
            (0.3, 0.44),
            (-0.05, 0.6),
            (0.4, 0.72),
            (0.88, 0.74),
        ],
    ),
    (
        "Fisarmonica",
        &[
            (1.4, 1.0),
            (2.6, 1.0),
            (2.95, 0.8),
            (2.9, 0.3),
            (2.75, 0.0),
            (2.55, 0.3),
            (2.45, 0.6),
            (2.25, 0.65),
            (2.15, 0.3),
            (2.0, 0.0),
            (1.8, 0.3),
            (1.7, 0.6),
            (1.5, 0.65),
            (1.4, 0.3),
            (1.25, 0.0),
            (1.05, 0.3),
            (0.95, 0.6),
            (0.75, 0.65),
            (0.65, 0.3),
            (0.5, 0.0),
            (0.25, 0.1),
            (0.05, 0.5),
            (0.3, 0.95),
        ],
    ),
    (
        "Balena",
        &[
            (1.6, 1.0),
            (2.3, 0.95),
            (2.8, 0.75),
            (3.0, 0.45),
            (2.85, 0.15),
            (2.4, 0.0),
            (1.7, 0.05),
            (1.1, 0.25),
            (0.75, 0.4),
            (0.45, 0.28),
            (0.25, 0.02),
            (0.06, 0.12),
            (0.32, 0.5),
            (0.06, 0.88),
            (0.25, 0.98),
            (0.45, 0.72),
            (0.75, 0.66),
            (1.1, 0.85),
        ],
    ),
    (
        "Pizza",
        &[
            (0.45, 1.0),
            (1.4, 0.88),
            (2.3, 0.7),
            (3.0, 0.5),
            (2.3, 0.3),
            (1.4, 0.12),
            (0.45, 0.0),
            (0.2, 0.08),
            (0.08, 0.25),
            (0.18, 0.4),
            (0.04, 0.55),
            (0.16, 0.72),
            (0.06, 0.88),
            (0.2, 0.98),
        ],
    ),
    (
        "Chitarra",
        &[
            (0.6, 1.0),
            (0.95, 0.95),
            (1.2, 0.8),
            (1.45, 0.86),
            (1.75, 0.74),
            (1.98, 0.63),
            (2.65, 0.63),
            (2.78, 0.74),
            (3.12, 0.74),
            (3.18, 0.5),
            (3.12, 0.26),
            (2.78, 0.26),
            (2.65, 0.36),
            (1.98, 0.36),
            (1.75, 0.24),
            (1.45, 0.12),
            (1.2, 0.2),
            (0.95, 0.05),
            (0.5, 0.0),
            (0.1, 0.2),
            (0.0, 0.55),
            (0.2, 0.88),
        ],
    ),
    (
        "Fungo",
        &[
            (1.3, 1.0),
            (1.7, 1.0),
            (1.74, 0.66),
            (2.3, 0.62),
            (2.8, 0.5),
            (2.55, 0.15),
            (1.5, 0.0),
            (0.45, 0.15),
            (0.2, 0.5),
            (0.7, 0.62),
            (1.26, 0.66),
        ],
    ),
    (
        "Nuvola",
        &[
            (1.3, 1.0),
            (2.3, 1.0),
            (2.75, 0.82),
            (2.85, 0.58),
            (2.6, 0.45),
            (2.4, 0.35),
            (2.15, 0.12),
            (1.85, 0.22),
            (1.55, 0.0),
            (1.25, 0.2),
            (0.95, 0.15),
            (0.7, 0.38),
            (0.45, 0.4),
            (0.15, 0.62),
            (0.4, 0.98),
        ],
    ),
    (
        "Trenino",
        &[
            (0.75, 1.0),
            (1.0, 0.92),
            (1.15, 0.78),
            (1.4, 0.92),
            (1.65, 1.0),
            (1.9, 0.92),
            (2.05, 0.78),
            (2.3, 0.92),
            (2.55, 0.98),
            (2.8, 0.92),
            (2.95, 0.7),
            (2.85, 0.45),
            (2.5, 0.42),
            (2.45, 0.05),
            (2.12, 0.05),
            (2.1, 0.42),
            (1.4, 0.42),
            (1.25, 0.35),
            (1.22, 0.08),
            (0.4, 0.05),
            (0.32, 0.5),
            (0.3, 0.78),
            (0.5, 0.92),
        ],
    ),
    (
        "Bacio",
        &[
            (1.5, 1.0),
            (2.3, 0.88),
            (3.0, 0.45),
            (2.35, 0.05),
            (1.85, 0.08),
            (1.5, 0.27),
            (1.15, 0.08),
            (0.65, 0.05),
            (0.0, 0.45),
            (0.7, 0.88),
        ],
    ),
    (
        "Martello",
        &[
            (2.45, 1.0),
            (2.85, 1.0),
            (2.98, 0.6),
            (2.95, 0.08),
            (2.62, 0.0),
            (2.4, 0.14),
            (2.32, 0.44),
            (0.12, 0.44),
            (0.0, 0.59),
            (0.12, 0.74),
            (2.3, 0.74),
            (2.35, 0.92),
        ],
    ),
    (
        "Chiave",
        &[
            (2.05, 1.0),
            (2.28, 0.98),
            (2.32, 0.8),
            (2.45, 0.74),
            (2.58, 0.8),
            (2.62, 0.98),
            (2.88, 1.0),
            (2.96, 0.62),
            (2.9, 0.35),
            (1.0, 0.35),
            (0.8, 0.1),
            (0.45, 0.0),
            (0.1, 0.15),
            (0.0, 0.5),
            (0.1, 0.85),
            (0.45, 0.98),
            (0.8, 0.85),
            (1.0, 0.63),
            (1.95, 0.63),
            (2.0, 0.8),
        ],
    ),
    (
        "Serpente",
        &[
            (3.045, 1.0),
            (3.436, 0.834),
            (3.436, 0.597),
            (3.045, 0.431),
            (2.784, 0.538),
            (2.607, 0.559),
            (2.429, 0.499),
            (2.251, 0.376),
            (2.073, 0.225),
            (1.896, 0.089),
            (1.718, 0.006),
            (1.54, 0.0),
            (1.362, 0.073),
            (1.185, 0.204),
            (1.007, 0.356),
            (0.829, 0.485),
            (0.652, 0.555),
            (0.474, 0.546),
            (0.059, 0.638),
            (0.474, 0.901),
            (0.652, 0.91),
            (0.829, 0.84),
            (1.007, 0.711),
            (1.185, 0.559),
            (1.362, 0.428),
            (1.54, 0.355),
            (1.718, 0.361),
            (1.896, 0.444),
            (2.073, 0.58),
            (2.251, 0.731),
            (2.429, 0.854),
            (2.607, 0.914),
            (2.784, 0.893),
        ],
    ),
    (
        "Razzo",
        &[
            (0.12, 1.0),
            (0.5, 0.78),
            (0.8, 0.7),
            (2.4, 0.7),
            (3.0, 0.5),
            (2.4, 0.3),
            (0.8, 0.3),
            (0.5, 0.22),
            (0.12, 0.0),
            (0.05, 0.12),
            (0.3, 0.36),
            (0.18, 0.5),
            (0.3, 0.64),
            (0.05, 0.88),
        ],
    ),
    (
        "Aereo",
        &[
            (1.2, 1.0),
            (1.45, 1.0),
            (2.0, 0.65),
            (2.6, 0.65),
            (3.0, 0.5),
            (2.6, 0.35),
            (2.0, 0.35),
            (1.45, 0.0),
            (1.2, 0.0),
            (1.45, 0.35),
            (0.5, 0.35),
            (0.25, 0.1),
            (0.05, 0.1),
            (0.15, 0.36),
            (0.05, 0.5),
            (0.15, 0.64),
            (0.05, 0.9),
            (0.25, 0.9),
            (0.5, 0.65),
            (1.45, 0.65),
        ],
    ),
    (
        "Lumaca",
        &[
            (0.6, 1.0),
            (2.4, 1.0),
            (2.75, 0.92),
            (2.82, 0.62),
            (3.0, 0.2),
            (2.85, 0.08),
            (2.68, 0.42),
            (2.55, 0.1),
            (2.38, 0.16),
            (2.42, 0.6),
            (2.0, 0.7),
            (1.9, 0.4),
            (1.5, 0.02),
            (0.9, 0.05),
            (0.6, 0.4),
            (0.4, 0.75),
            (0.1, 0.92),
        ],
    ),
    (
        "Gondola",
        &[
            (1.5, 1.0),
            (2.3, 0.92),
            (2.8, 0.62),
            (3.05, 0.08),
            (2.88, 0.0),
            (2.6, 0.46),
            (1.5, 0.68),
            (0.6, 0.52),
            (0.12, 0.18),
            (0.0, 0.28),
            (0.3, 0.76),
            (0.8, 0.94),
        ],
    ),
    (
        "Osso",
        &[
            (0.35, 1.0),
            (0.6, 0.9),
            (0.8, 0.65),
            (2.2, 0.65),
            (2.4, 0.9),
            (2.65, 1.0),
            (2.95, 0.82),
            (2.85, 0.5),
            (2.95, 0.18),
            (2.65, 0.0),
            (2.4, 0.1),
            (2.2, 0.35),
            (0.8, 0.35),
            (0.6, 0.1),
            (0.35, 0.0),
            (0.05, 0.18),
            (0.15, 0.5),
            (0.05, 0.82),
        ],
    ),
    (
        "Dente",
        &[
            (0.75, 1.0),
            (0.95, 0.95),
            (1.05, 0.6),
            (1.3, 0.5),
            (1.55, 0.6),
            (1.65, 0.95),
            (1.85, 1.0),
            (2.05, 0.7),
            (2.3, 0.35),
            (2.2, 0.05),
            (1.85, 0.12),
            (1.55, 0.0),
            (1.2, 0.1),
            (0.8, 0.0),
            (0.45, 0.3),
            (0.6, 0.7),
        ],
    ),
    (
        "Otto",
        &[
            (0.6, 1.0),
            (1.05, 0.9),
            (1.95, 0.1),
            (2.5, 0.02),
            (2.95, 0.35),
            (2.9, 0.75),
            (2.5, 0.98),
            (1.95, 0.9),
            (1.05, 0.1),
            (0.5, 0.02),
            (0.05, 0.35),
            (0.1, 0.75),
        ],
    ),
];

type Seg = [(f64, f64); 4];

/// Catmull-Rom chiusa → segmenti di Bézier cubiche.
fn segments(p: &[(f64, f64)]) -> Vec<Seg> {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (p0, p1, p2, p3) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n], p[(i + 2) % n]);
            [
                p1,
                (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0),
                (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0),
                p2,
            ]
        })
        .collect()
}

fn bezier(s: &Seg, t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (a * s[0].0 + b * s[1].0 + c * s[2].0 + d * s[3].0, a * s[0].1 + b * s[1].1 + c * s[2].1 + d * s[3].1)
}

/// Punti fitti lungo un circuito (unità del disegno, prima della normalizzazione).
fn sample(segs: &[Seg], k: usize) -> Vec<(f64, f64)> {
    segs.iter().flat_map(|s| (0..k).map(move |i| bezier(s, i as f64 / k as f64))).collect()
}

/// Quanti circuiti ci sono.
pub fn circuits() -> usize {
    LAYOUTS.len()
}

/// Il circuito numero `i`, normalizzato nel riquadro 0..1000.
pub fn circuit(i: usize) -> Circuit {
    let (name, pts) = LAYOUTS[i % LAYOUTS.len()];
    let segs = segments(pts);
    let s = sample(&segs, 32);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (x, y) in &s {
        x0 = x0.min(*x);
        y0 = y0.min(*y);
        x1 = x1.max(*x);
        y1 = y1.max(*y);
    }
    let (w, h) = ((x1 - x0).max(1e-6), (y1 - y0).max(1e-6));
    let f = |p: (f64, f64)| format!("{:.1} {:.1}", (p.0 - x0) / w * 1000.0, (p.1 - y0) / h * 1000.0);
    let mut cmd = format!("M {}", f(segs[0][0]));
    for sg in &segs {
        cmd += &format!(" C {} {} {}", f(sg[1]), f(sg[2]), f(sg[3]));
    }
    cmd += " Z";
    Circuit { name, aspect: w / h, commands: cmd, paddock: PADDOCK }
}

/// Il circuito di un gruppo: più membri, circuito più lungo e articolato (fra quelli adatti,
/// la scelta dipende dal codice, così tutti nel gruppo vedono lo stesso).
pub fn circuit_for(code: &str, members: usize) -> usize {
    let pool: &[usize] = match members {
        0..=2 => &[0, 1],
        3..=4 => &[1, 2, 3],
        5..=7 => &[3, 4],
        _ => &[4, 5],
    };
    let h = code.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    pool[h as usize % pool.len()]
}

/// Nome del circuito `i` (per il selettore dell'amministratore).
pub fn circuit_name(i: usize) -> &'static str {
    LAYOUTS[i % LAYOUTS.len()].0
}

/// Il circuito del giorno: quello fissato dall'amministratore, altrimenti uno diverso ogni
/// giorno fra tutti (`day` = giorni dal 1970, UTC: lo stesso per tutti nel gruppo; dipende anche
/// dal codice, così gruppi diversi non corrono tutti sullo stesso).
pub fn circuit_today(code: &str, fixed: Option<u32>, day: i64) -> usize {
    if let Some(c) = fixed {
        if (c as usize) < LAYOUTS.len() {
            return c as usize;
        }
    }
    let h = code.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let n = LAYOUTS.len() as i64;
    ((day + h as i64 % n).rem_euclid(n)) as usize
}

/// Quanto è grande il circuito (1 = da soli): cresce con il numero di membri.
pub fn circuit_scale(members: usize) -> f64 {
    (1.0 + 0.15 * members.saturating_sub(1) as f64).min(2.2)
}

/// Punti del circuito `i` a passo uniforme lungo la pista, in unità dell'altezza
/// (x da 0 a `aspect`, y da 0 a 1, y verso il basso), con la lunghezza totale. Gli stessi punti
/// della strada disegnata (`commands`): la mappa a pixel li usa per stare sotto la gara.
pub fn track_samples(i: usize) -> (Vec<(f64, f64)>, f64) {
    let (_, pts) = LAYOUTS[i % LAYOUTS.len()];
    let raw = sample(&segments(pts), 48);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (x, y) in &raw {
        x0 = x0.min(*x);
        y0 = y0.min(*y);
        x1 = x1.max(*x);
        y1 = y1.max(*y);
    }
    let h = (y1 - y0).max(1e-6);
    let pts: Vec<(f64, f64)> = raw.iter().map(|(x, y)| ((x - x0) / h, (y - y0) / h)).collect();
    let n = pts.len();
    let mut cum = vec![0.0; n + 1];
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        cum[k + 1] = cum[k] + ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    }
    let total = cum[n];
    // ricampionamento a passo uniforme (come `point-at` di Slint, che va per lunghezza)
    let m = 600;
    let mut out = Vec::with_capacity(m);
    let mut k = 0;
    for j in 0..m {
        let d = total * j as f64 / m as f64;
        while k + 1 < n && cum[k + 1] < d {
            k += 1;
        }
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let t = ((d - cum[k]) / (cum[k + 1] - cum[k]).max(1e-9)).clamp(0.0, 1.0);
        out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
    }
    (out, total)
}

/// Lunghezza del circuito `i` in altezze del circuito.
pub fn circuit_length(i: usize) -> f64 {
    track_samples(i).1
}

/// Distanza (in px della monoposto) tra il bordo della strada e il centro della macchina
/// ferma al pit stop; la stessa costante è in `pages.slint` (`pit-off`).
pub const PIT_OFF_PX: f64 = 30.0;
/// Distanza tra due piazzole in fila (px della monoposto; `pages.slint`, `car.stack`).
pub const PIT_ROW_PX: f64 = 50.0;
/// Tratto percorso lungo la pista per uscire fino alla piazzola (px della monoposto, lunga
/// 36): la macchina continua dritta e scarta dolcemente; più lungo per le file lontane, così
/// la sterzata resta morbida. Le stesse costanti sono in `ui/pages/group.slint` (`run-px`).
pub const PIT_RUN_PX: f64 = 170.0;
pub const PIT_RUN_ROW_PX: f64 = 90.0;

/// Frazione di giro percorsa per uscire di pista fino alla piazzola della fila `level`.
pub fn pit_run(circuit: usize, members: usize, level: u32) -> f64 {
    let sw = 0.13 / circuit_scale(members).sqrt();
    let px = 0.3 * sw / 20.0;
    (PIT_RUN_PX + level as f64 * PIT_RUN_ROW_PX) * px / circuit_length(circuit)
}

/// Dove si ferma ciascuna macchina al pit stop (`stops` = frazioni di giro in cui ha lasciato
/// la corsia; la piazzola è più avanti di [`pit_run`]): lato (+1 = a destra della marcia, -1 =
/// a sinistra) e fila (0 = la più vicina alla pista). Ogni
/// piazzola, con le misure del disegno, deve stare fuori dalla strada e non sovrapporsi alle
/// altre (anche quando due vanno in pausa nello stesso punto): si prova l'esterno, poi
/// l'interno, poi file sempre più lontane.
pub fn pit_places(circuit: usize, members: usize, stops: &[f64]) -> Vec<(f64, u32)> {
    let (pts, length) = track_samples(circuit);
    let m = pts.len();
    // misure in altezze del circuito, come in RaceView: carreggiata 0,13 / √scala, macchina
    // larga 0,3 della carreggiata (20 px)
    let sw = 0.13 / circuit_scale(members).sqrt();
    let px = 0.3 * sw / 20.0;
    // rettangolo della piazzola nel riferimento della macchina (px): lungo la marcia u,
    // verso l'esterno v (centro della macchina in 0, 0)
    let (u0, u1, v0, v1) = (-34.0, 36.0, -13.0, 29.0);
    let fits = |f: f64, side: f64, level: u32| -> bool {
        let f = f + pit_run(circuit, members, level);
        let j = (f.rem_euclid(1.0) * m as f64) as usize % m;
        let (p, q) = (pts[j], pts[(j + 1) % m]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-9);
        let (tx, ty) = (dx / l, dy / l);
        let (nx, ny) = (-ty * side, tx * side);
        let off = sw / 2.0 + (PIT_OFF_PX + level as f64 * PIT_ROW_PX) * px;
        let lim = (sw / 2.0 + 0.012).powi(2);
        (0..=8).all(|a| {
            (0..=5).all(|b| {
                let u = (u0 + (u1 - u0) * a as f64 / 8.0) * px;
                let v = off + (v0 + (v1 - v0) * b as f64 / 5.0) * px;
                let (x, y) = (p.0 + tx * u + nx * v, p.1 + ty * u + ny * v);
                pts.iter().all(|t| (t.0 - x).powi(2) + (t.1 - y).powi(2) >= lim)
            })
        })
    };
    let pad_len = (u1 - u0) * px + 0.02;
    let mut placed: Vec<(f64, f64, u32)> = Vec::new();
    let mut out = Vec::with_capacity(stops.len());
    for &f in stops {
        let free = |side: f64, level: u32, placed: &[(f64, f64, u32)]| {
            placed.iter().all(|(g, s, l)| {
                // stessa fila: stessa distanza percorsa per uscire, conta il punto di partenza
                let d = (f - g).rem_euclid(1.0);
                *s != side || *l != level || d.min(1.0 - d) * length >= pad_len
            })
        };
        let choice = (0..4u32)
            .flat_map(|level| [(1.0, level), (-1.0, level)])
            .find(|&(side, level)| free(side, level, &placed) && fits(f, side, level))
            .unwrap_or_else(|| {
                // nessun posto libero vicino: la prima fila esterna non occupata
                (0..16).map(|l| (1.0, l)).find(|&(s, l)| free(s, l, &placed)).unwrap_or((1.0, 0))
            });
        placed.push((f, choice.0, choice.1));
        out.push(choice);
    }
    out
}

/// Area con segno (positiva = senso antiorario sullo schermo, con y verso il basso).
#[cfg(test)]
fn screen_ccw(pts: &[(f64, f64)]) -> bool {
    let n = pts.len();
    let a: f64 = (0..n).map(|i| pts[i].0 * pts[(i + 1) % n].1 - pts[(i + 1) % n].0 * pts[i].1).sum();
    a < 0.0
}

fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yesterday_ghost_follows_the_clock() {
        // ieri: 10:00-11:00 a ×2, 15:00-16:00 a ×1; 10800 punti, il doppio con un altro dispositivo
        let day = 1_790_035_200;
        let seg = |h: i64, mult: f64| StudySeg {
            start: day + h * 3600,
            end: day + (h + 1) * 3600,
            mult,
            ..Default::default()
        };
        let mut log = StudyLog::default();
        assert_eq!(log.ghost(day + 100_000, &chrono::Utc), None);
        log.past.push(SessLedger { start: 0, end: 1, segs: vec![seg(10, 2.0), seg(15, 1.0)] });
        let key = chrono::DateTime::from_timestamp(day, 0).unwrap().format("%Y-%m-%d").to_string();
        log.pts.insert(key, 21_600.0);
        let at = |min: i64| log.ghost(day + 86_400 + min * 60, &chrono::Utc).unwrap();
        assert_eq!(at(9 * 60), (0.0, 0.0));
        assert_eq!(at(10 * 60 + 30), (7200.0, 4.0));
        assert_eq!(at(12 * 60), (14_400.0, 0.0));
        assert_eq!(at(20 * 60), (21_600.0, 0.0));
        assert_eq!(log.ghost(day + 2 * 86_400 + 60, &chrono::Utc), None, "il giorno dopo non c'è più");
    }

    #[test]
    fn invites() {
        let code = new_code();
        assert_eq!(code.len(), 19);
        let link = invite_link(&code, "Ripasso di Anatomia");
        assert!(link.starts_with(APP_URL));
        let (c, n) = parse_invite(&link).unwrap();
        assert_eq!(c, code);
        assert_eq!(n, "Ripasso di Anatomia");
        assert_eq!(parse_invite(&code.to_lowercase().replace('-', " ")).unwrap().0, code);
        assert!(parse_invite("ciao").is_none());
        assert_eq!(room(&code).tag, room(&code.to_lowercase()).tag);
    }

    const ONE: crate::score::Score = crate::score::Score::ONE;

    #[test]
    fn camera_follows_me_or_someone_at_random() {
        let others = [("a", false), ("b", false), ("c", false)];
        let with_me = [("a", false), ("b", false), ("io", true)];
        let cam = |c: Option<&str>, l: Option<&str>, r: &[(&str, bool)], s: u64| camera_car(c, l, r, s);
        // in pista: sempre la propria, chiunque si guardasse prima
        for seed in 0..9 {
            assert_eq!(cam(None, Some("a"), &with_me, seed).as_deref(), Some("io"));
        }
        // scelto a mano dalla sua scheda: lui, finché è in pista
        assert_eq!(cam(Some("b"), None, &with_me, 0).as_deref(), Some("b"));
        assert_eq!(cam(Some("z"), None, &with_me, 0).as_deref(), Some("io"));
        // non in pista: uno a caso (tutti possibili), poi sempre lo stesso finché corre
        let seen: BTreeSet<_> = (0..9).filter_map(|s| cam(None, None, &others, s)).collect();
        assert_eq!(seen.len(), 3);
        for seed in 0..9 {
            assert_eq!(cam(None, Some("c"), &others, seed).as_deref(), Some("c"));
        }
        assert!(cam(None, Some("z"), &others, 1).is_some());
        // nessuno in pista
        assert_eq!(cam(Some("a"), Some("b"), &[], 5), None);
    }

    #[test]
    fn card_priority_for_the_same_device() {
        let now = 1_000_000;
        let st = |at: i64, total: u64| Status { name: "B".into(), uid: "b".into(), at, total, ..Default::default() };
        let card = |at: i64, total: u64, seen: i64| Card { dev: "b1".into(), seen, status: st(at, total) };
        let mut g = Group { code: "X".into(), ..Default::default() };
        // copia di un altro membro, poi una più vecchia (istantanea di ieri): vince la più recente
        assert!(g.card_in(card(now - 600, 3000, now - 600), now));
        assert!(!g.card_in(card(now - 86_400, 1000, now - 86_400), now));
        assert_eq!(g.members["b"].devices["b1"].status.total, 3000);
        // stesso istante: la scheda del dispositivo stesso vince sulla copia, la copia no
        assert!(!g.card_in(card(now - 600, 2900, now - 600), now));
        assert!(g.card_in_from(card(now - 600, 3001, now - 600), now, true));
        assert_eq!(g.members["b"].devices["b1"].status.total, 3001);
        // la mappa di calore che manca arriva anche da una copia più vecchia, senza cambiare i tempi
        let mut old = card(now - 900, 10, now - 900);
        old.status.hist = Some(Hist::default());
        assert!(g.card_in(old.clone(), now));
        let d = &g.members["b"].devices["b1"];
        assert!(d.status.hist.is_some());
        assert_eq!((d.status.total, d.last_seen), (3001, now - 600));
        assert!(!g.card_in(old, now), "già completa: niente da cambiare");
        // lo stato dal vivo vince su tutto, anche su una scheda del dispositivo con lo stesso istante
        g.status_in("b1", st(now - 5, 3100), now - 5);
        assert!(!g.card_in_from(card(now - 5, 9999, now - 5), now, true));
        assert_eq!(g.members["b"].devices["b1"].status.total, 3100);
        // più dispositivi della stessa persona: schede distinte, che si sommano
        assert!(g.card_in(Card { dev: "b2".into(), seen: now - 700, status: st(now - 700, 500) }, now));
        assert_eq!(g.members["b"].devices.len(), 2);
        // lo stesso dispositivo con l'id di prima (scheda lasciata prima di allinearsi): niente
        // doppione se arriva dopo quella nuova...
        let mut stale = card(now - 3000, 50, now - 3000);
        stale.dev = "b2".into();
        stale.status.uid = "b2".into();
        assert!(!g.card_in(stale.clone(), now));
        assert!(!g.members.contains_key("b2"));
        // ...e se arriva prima, la scheda nuova (con l'id vecchio in `prev`) unisce le due voci
        let mut h = Group { code: "X".into(), ..Default::default() };
        assert!(h.card_in(stale, now));
        let mut fresh = Card { dev: "b2".into(), seen: now - 700, status: st(now - 700, 500) };
        fresh.status.prev = vec!["b2".into()];
        assert!(h.card_in(fresh, now));
        assert_eq!(h.members.keys().collect::<Vec<_>>(), vec!["b"]);
        // senza `prev`: la scheda più recente sposta il dispositivo e la voce vuota sparisce
        let mut k = Group { code: "X".into(), ..Default::default() };
        let mut old_id = card(now - 3000, 50, now - 3000);
        old_id.status.uid = "vecchio".into();
        assert!(k.card_in(old_id, now));
        assert!(k.card_in(card(now - 600, 3000, now - 600), now));
        assert_eq!(k.members.keys().collect::<Vec<_>>(), vec!["b"]);
    }

    #[test]
    fn cards_reach_who_was_offline() {
        let now = 1_000_000;
        let st = |uid: &str, at: i64, total: u64| Status {
            name: uid.to_uppercase(),
            uid: uid.into(),
            at,
            total,
            state: State::Studying,
            ..Default::default()
        };
        // A ha visto B (ora offline) e C (collegato adesso)
        let mut a = Group { code: "X".into(), ..Default::default() };
        a.status_in("b1", st("b", now - 600, 3000), now - 600);
        a.status_in("c1", st("c", now - 5, 100), now - 5);
        let cards = a.cards(now, "a1");
        assert_eq!(cards.len(), 1, "solo chi non è collegato");
        assert_eq!(cards[0].dev, "b1");
        // D arriva dopo e non ha mai incontrato B: la scheda lo porta in classifica, non collegato
        let mut d = Group { code: "X".into(), ..Default::default() };
        assert!(d.card_in(cards[0].clone(), now));
        let m = &d.members["b"];
        assert_eq!(m.status.total, 3000);
        assert!(now - m.devices["b1"].last_seen >= ONLINE_SECS);
        // la stessa scheda (o una più vecchia) non cambia niente; lo stato vero vince
        assert!(!d.card_in(cards[0].clone(), now));
        d.status_in("b1", st("b", now, 3600), now);
        assert!(!d.card_in(cards[0].clone(), now + 1));
        assert_eq!(d.members["b"].status.total, 3600);
        // i rimossi non tornano
        let mut e = Group { code: "X".into(), removed: vec!["b".into()], ..Default::default() };
        assert!(!e.card_in(cards[0].clone(), now));
        // le schede stanno in messaggi piccoli
        let many: Vec<Card> = (0..50).map(|i| Card { dev: format!("d{i}"), ..cards[0].clone() }).collect();
        let chunks = card_chunks(many, 4000);
        assert!(chunks.len() > 1 && chunks.iter().all(|c| serde_json::to_string(c).unwrap().len() <= 4000));
        assert_eq!(chunks.iter().map(Vec::len).sum::<usize>(), 50);
    }

    /// Orologio di prova nel fuso di Roma d'inverno (UTC+1).
    fn clock(y: i32, mo: u32, d: u32, h: u32, mi: u32, sec: u32) -> Clock {
        let tz = chrono::FixedOffset::east_opt(3600).unwrap();
        let now = tz.with_ymd_and_hms(y, mo, d, h, mi, sec).unwrap().timestamp();
        Clock::new(now, &tz)
    }

    #[test]
    fn study_time_and_ranking() {
        let c = clock(2026, 11, 12, 10, 0, 0); // giovedì
        let today = c.today;
        let mut log = StudyLog::default();
        log.add(today, 1800);
        log.add(today - Duration::days(1), 600);
        log.add(today - Duration::days(10), 100);
        assert_eq!(log.day(today), 1800);
        assert_eq!(log.week(today), 2400);
        assert_eq!(log.month(today), 2500);
        assert_eq!(log.total(), 2500);
        let me = my_status("Io", 1, State::Studying, &log, Some(c.now - 60), &c, true, ONE);
        assert_eq!((me.today, me.week, me.month), (1860, 2460, 2560));
        assert_eq!(me.hist.as_ref().unwrap().secs[..2], [1860, 600]);
        // chi studia continua a contare, al secondo
        let later = Clock { now: c.now + 101, ..c };
        assert_eq!(live(&me, &later).0, 1961);
        // uno stato di ieri non conta per oggi (ma per la settimana e il mese sì)
        let old = Status {
            day: "2026-11-11".into(),
            today: 999,
            week: 999,
            month: 999,
            total: 999,
            at: c.now,
            ..Default::default()
        };
        assert_eq!(live(&old, &c), (0, 999, 999, 999));
        let a = Status { name: "A".into(), today: 10, day: "2026-11-12".into(), ..Default::default() };
        let b = Status { name: "B".into(), today: 11, day: "2026-11-12".into(), ..Default::default() };
        let order = standings([("a", &a), ("b", &b)].into_iter(), &c, Period::Today);
        assert_eq!(order[0].0, "b");
        assert_eq!(fmt_secs(3725), "1 h 02 min 05 s");
        assert_eq!(fmt_secs(249), "4 min 09 s");
        assert_eq!(fmt_secs(12), "12 s");
    }

    #[test]
    fn periods_start_exactly_at_midnight() {
        // domenica 31/1 ore 23:00 → lunedì 1/2 ore 01:00: giorno, settimana e mese nuovi
        let tz = chrono::FixedOffset::east_opt(3600).unwrap();
        let start = clock(2027, 1, 31, 23, 0, 0);
        let c = clock(2027, 2, 1, 1, 0, 0);
        let s = Status {
            state: State::Studying,
            day: "2027-01-31".into(),
            today: 500,
            week: 5000,
            month: 50_000,
            total: 90_000,
            at: start.now,
            ..Default::default()
        };
        // solo l'ora dopo mezzanotte conta per oggi, la settimana e il mese nuovi
        assert_eq!(live(&s, &c), (3600, 3600, 3600, 90_000 + 7200));
        // a mezzanotte e un secondo, solo quel secondo
        let c1 = clock(2027, 2, 1, 0, 0, 1);
        assert_eq!(live(&s, &c1).0, 1);
        // il registro divide il tratto alla mezzanotte
        let mut log = StudyLog::default();
        log.add_span(start.now, c.now, "Quiz · Chimica", &tz);
        assert_eq!(log.what(c.today), vec![("Quiz · Chimica".to_string(), 3600)]);
        assert_eq!(log.day(start.today), 3600);
        assert_eq!(log.day(c.today), 3600);
        assert_eq!(log.month(c.today), 3600);
        assert_eq!(log.week(c.today), 3600);
        // chi manda lo stato fa lo stesso conto
        let me = my_status("Io", 1, State::Studying, &StudyLog::default(), Some(start.now), &c, false, ONE);
        assert_eq!((me.today, me.week, me.month, me.total), (3600, 3600, 3600, 7200));
        // un dispositivo sparito ieri sera non porta niente a oggi
        let (f, on) = frozen(&s, start.now + 1800, &c);
        assert!(!on);
        assert_eq!(live(&f, &c), (0, 0, 0, 90_000 + 1800));
        // mappa di calore riallineata su oggi
        let h = Hist {
            day: "2027-01-31".into(),
            secs: vec![7, 8],
            what: vec![vec![("Flashcard".into(), 7)]],
            ..Default::default()
        };
        assert_eq!(h.on(c.today)[..3], [0, 7, 8]);
        assert_eq!(h.what_on(c.today, 1), vec![("Flashcard".to_string(), 7)]);
        assert!(h.what_on(c.today, 0).is_empty());
        // punti: il moltiplicatore vale per il tratto in corso, con gli stessi confini
        let mut p = s.clone();
        p.pts = [100.0, 1000.0, 5000.0, 9000.0];
        p.mult = 2.0;
        assert_eq!(live_pts(&p, &c), [7200.0, 7200.0, 7200.0, 9000.0 + 14400.0]);
        let mut log = StudyLog::default();
        log.add_points(start.now, c.now, 2.0, &tz);
        assert_eq!(log.points(c.today), [7200.0, 7200.0, 7200.0, 14400.0]);
        // identificativi dello stesso utente: tutti scelgono lo stesso
        assert_eq!(pick_user_id("u123456789abcdef", "0011223344556677"), "u123456789abcdef");
        assert_eq!(pick_user_id("0011223344556677", "u123456789abcdef"), "u123456789abcdef");
        assert_eq!(pick_user_id("u2", "u1"), pick_user_id("u1", "u2"));
        assert_eq!(pick_user_id("", "abc"), "abc");
    }

    #[test]
    fn circuits_are_closed_and_oriented() {
        for (i, (_, pts)) in LAYOUTS.iter().enumerate() {
            let c = circuit(i);
            assert!(c.commands.starts_with("M ") && c.commands.ends_with(" Z"));
            assert!(c.aspect > 1.5 && c.aspect < 4.0, "{} {}", c.name, c.aspect);
            // partenza in basso, verso destra, esterno a destra
            assert!(pts[0].1 >= 0.97 && pts[1].0 > pts[0].0, "{}", c.name);
            // l'Otto si incrocia: i due anelli girano in versi opposti, l'area si annulla
            if c.name != "Otto" {
                assert!(screen_ccw(&sample(&segments(pts), 16)), "{}", c.name);
            }
        }
        let code = new_code();
        assert_eq!(circuit_for(&code, 2), circuit_for(&code, 2));
        assert!(circuit_for(&code, 10) >= 4);
        assert!(circuit_scale(1) == 1.0 && circuit_scale(30) <= 2.2);
    }

    #[test]
    fn the_daily_circuit_rotates_through_all_of_them() {
        // tutti i circuiti, anche gli ultimi aggiunti, escono in giorni consecutivi, per ogni gruppo
        let n = circuits();
        assert_eq!(n, LAYOUTS.len());
        for code in [new_code(), new_code(), "ABC".to_string()] {
            let mut seen: Vec<usize> = (20_000..20_000 + n as i64).map(|d| circuit_today(&code, None, d)).collect();
            seen.sort();
            assert_eq!(seen, (0..n).collect::<Vec<_>>(), "{code}");
            // stesso giorno, stesso circuito; quello fissato vince, se esiste
            assert_eq!(circuit_today(&code, None, 20_123), circuit_today(&code, None, 20_123));
            assert_eq!(circuit_today(&code, Some(n as u32 - 1), 20_123), n - 1);
            assert!(circuit_today(&code, Some(n as u32 + 5), 20_123) < n);
        }
    }

    #[test]
    fn pit_crews_vary_but_are_stable() {
        let mut sizes = std::collections::BTreeSet::new();
        for seed in 0..200u64 {
            let c = pit_crew(seed);
            assert!((3..=7).contains(&c.len()));
            assert_eq!(c, pit_crew(seed));
            // nessuno verso la pista (lato -y oltre la carrozzeria)
            assert!(c.iter().all(|m| m.y >= 2.0));
            sizes.insert(c.len());
        }
        assert!(sizes.len() >= 4);
    }

    #[test]
    fn users_with_more_devices_and_admin() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 12).unwrap();
        let day = "2026-11-12".to_string();
        let now = 1_000_000;
        assert_eq!(user_id("Gianni", "segreta123", "d1"), user_id(" gianni", "segreta123", "d2"));
        assert_eq!(user_id("", "", "d1"), "d1");
        let uid = user_id("Gianni", "segreta123", "d1");
        let mut g = Group { code: "X".into(), admin: "boss".into(), ..Default::default() };
        // una voce vecchia con l'id del dispositivo passa sotto l'id utente
        g.status_in("d1", Status { today: 100, day: day.clone(), at: now, ..Default::default() }, now);
        g.status_in(
            "d1",
            Status { uid: uid.clone(), today: 600, day: day.clone(), at: now, ..Default::default() },
            now,
        );
        g.status_in(
            "d2",
            Status {
                uid: uid.clone(),
                today: 300,
                day: day.clone(),
                at: now,
                state: State::Studying,
                ..Default::default()
            },
            now,
        );
        assert_eq!(g.members.len(), 1);
        let ck = |n: i64| Clock { now: n, today, day0: 0, week0: 0, month0: 0 };
        let (c, on) = combine(&g.members[&uid].device_list(&ck(now + 10)), &ck(now + 10));
        assert!(on);
        assert_eq!(c.state, State::Studying);
        assert_eq!(c.today, 600 + 300 + 10);
        // chi era in pista e tace da poco resta in gara (rete che salta, telefono in background)
        let (c, on) = combine(&g.members[&uid].device_list(&ck(now + 100)), &ck(now + 100));
        assert!(on && c.state == State::Studying);
        // dopo la tolleranza non è più in pista, ma il suo tempo resta
        let late = now + TRACK_GRACE_SECS + 5;
        let (c, on) = combine(&g.members[&uid].device_list(&ck(late)), &ck(late));
        assert!(!on && c.state == State::Idle && c.today >= 900);
        // solo l'amministratore autenticato toglie membri, e solo con firma valida e tempo coerente
        let (sk, pk) = new_admin_keypair();
        let (other_sk, other_pk) = new_admin_keypair();
        let sig = sign_info("X", "boss", "Nuovo", "", std::slice::from_ref(&uid), now, None, 0, &sk).unwrap();
        let other_sig = sign_info("X", "altro", "N", "", std::slice::from_ref(&uid), now, None, 0, &other_sk).unwrap();
        assert_eq!(
            g.apply_info("me", "altro", "N", "", std::slice::from_ref(&uid), now, &other_pk, &other_sig, None, 0, now),
            InfoResult::Ignored
        );
        assert_eq!(
            g.apply_info("me", "boss", "Nuovo", "", std::slice::from_ref(&uid), now, &pk, "", None, 0, now),
            InfoResult::Ignored
        );
        assert_eq!(
            g.apply_info("me", "boss", "Nuovo", "", std::slice::from_ref(&uid), now + 1000, &pk, &sig, None, 0, now),
            InfoResult::Ignored
        );
        assert_eq!(
            g.apply_info("me", "boss", "Nuovo", "", std::slice::from_ref(&uid), now, &pk, &sig, None, 0, now),
            InfoResult::Applied
        );
        assert!(g.members.is_empty() && g.name == "Nuovo");
        // chiave diversa non può sostituirsi nemmeno conoscendo l'id dell'amministratore
        let spoof_sig = sign_info("X", "boss", "Falso", "", &[], now + 1, None, 0, &other_sk).unwrap();
        assert_eq!(
            g.apply_info("me", "boss", "Falso", "", &[], now + 1, &other_pk, &spoof_sig, None, 0, now + 1),
            InfoResult::Ignored
        );
        g.status_in("d2", Status { uid: uid.clone(), ..Default::default() }, now);
        assert!(g.members.is_empty());
        assert_eq!(
            g.apply_info("me", "boss", "Nuovo", "", std::slice::from_ref(&uid), now, &pk, &sig, None, 0, now),
            InfoResult::Ignored
        );
        let kick_me = sign_info("X", "boss", "Nuovo", "", &["me".into()], now + 1, None, 0, &sk).unwrap();
        assert_eq!(
            g.apply_info("me", "boss", "Nuovo", "", &["me".into()], now + 1, &pk, &kick_me, None, 0, now + 1),
            InfoResult::Removed
        );
    }

    #[test]
    fn oldest_user_id_wins_between_own_devices() {
        // telefono aggiornato con l'id di sempre (0) e computer appena installato (adesso)
        assert_eq!(pick_user_id_since("ufffffffffffffff", 0, "u000000000000000", 1_700_000_000), "ufffffffffffffff");
        assert_eq!(pick_user_id_since("u000000000000000", 1_700_000_000, "ufffffffffffffff", 0), "ufffffffffffffff");
        // id del dispositivo contro id ricavato: vince sempre quello ricavato
        assert_eq!(pick_user_id_since("d1", 0, "u000000000000000", 9), "u000000000000000");
        // stessa età: come prima, il minore
        assert_eq!(pick_user_id_since("ub00000000000000", 5, "ua00000000000000", 5), "ua00000000000000");
    }

    #[test]
    fn unsigned_info_only_names_the_admin_of_legacy_groups() {
        let now = 3_000_000;
        // gruppo nato nella versione privata: l'amministratore si sa dalle impostazioni senza firma
        let mut g = Group { code: "L".into(), ..Default::default() };
        assert_eq!(
            g.apply_info("me", "uold", "Serali", "", &["uvittima".into()], now, "", "", None, 0, now),
            InfoResult::Applied
        );
        assert_eq!(g.admin, "uold");
        assert_eq!(g.name, "Serali");
        assert!(g.removed.is_empty(), "senza firma non si toglie nessuno");
        // un altro non può prendersi l'amministrazione
        assert_eq!(g.apply_info("me", "uevil", "X", "", &[], now + 1, "", "", None, 0, now + 1), InfoResult::Ignored);
        // gruppo già firmato: le impostazioni senza firma non valgono più
        let mut adm = Group { code: "L".into(), admin: "uold".into(), info_at: now + 2, ..Default::default() };
        adm.sign_current_info();
        assert_eq!(
            g.apply_info("me", "uold", &adm.name, "", &[], now + 2, &adm.admin_pk, &adm.admin_sig, None, 0, now + 2),
            InfoResult::Applied
        );
        assert_eq!(
            g.apply_info("me", "uold", "Falso", "", &[], now + 3, "", "", None, 0, now + 3),
            InfoResult::Ignored
        );
    }

    #[test]
    fn legacy_id_matches_previous_versions() {
        // stessa formula delle versioni precedenti: maiuscole e spazi del nome non contano
        let a = legacy_user_id("Gianni", "segreta123");
        assert_eq!(a, legacy_user_id(" gianni ", "segreta123"));
        assert!(a.starts_with('u') && a.len() == 16);
        assert_ne!(a, user_id("Gianni", "segreta123", "d1"), "i nuovi id restano quelli rafforzati");
    }

    #[test]
    fn session_device_gives_the_color() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 12).unwrap();
        let now = 1_000_000;
        let ck = Clock { now, today, day0: 0, week0: 0, month0: 0 };
        let pc = Status {
            color: 0x0000ff,
            skin: "ufo".into(),
            abiti: "mago,,,,".into(),
            state: State::Studying,
            at: now - 5,
            ..Default::default()
        };
        let phone = Status { color: 0xff0000, state: State::Idle, focus: true, at: now, ..Default::default() };
        let (c, _) = combine(&[(pc.clone(), true), (phone.clone(), true)], &ck);
        assert_eq!(c.color, 0x0000ff, "colore del PC che studia, anche se il telefono è più recente");
        assert_eq!(c.skin, "ufo", "e la sua skin");
        assert_eq!(c.abiti, "mago,,,,", "e i suoi abiti");
        let (c, _) = combine(&[(Status { state: State::Idle, ..pc }, true), (phone, true)], &ck);
        assert_eq!(c.color, 0xff0000, "nessuna sessione: il più recente");
        assert_eq!((c.skin.as_str(), c.abiti.as_str()), ("", ""));
        // gli stati vecchi senza skin si leggono ancora; la skin vuota non si manda
        let js = serde_json::to_string(&Status { name: "a".into(), ..Default::default() }).unwrap();
        assert!(!js.contains("skin") && !js.contains("abiti"));
        let old: Status = serde_json::from_str(&js).unwrap();
        assert_eq!(old.skin, "");
    }

    #[test]
    fn signed_info_survives_relay_and_legacy_admin_moves() {
        let now = 2_000_000;
        // A (amministratore) firma, B applica e ripete, C applica la copia di B
        let mut a =
            Group { code: "Q".into(), admin: "ua".into(), name: "  Studio serale  ".into(), ..Default::default() };
        a.removed.push("ux".into());
        a.info_at = now;
        a.sign_current_info();
        assert_eq!(a.name, "Studio serale");
        let mut b = Group { code: "Q".into(), admin: "ua".into(), ..Default::default() };
        assert_eq!(
            b.apply_info(
                "ub",
                &a.admin,
                &a.name,
                &a.photo,
                &a.removed,
                a.info_at,
                &a.admin_pk,
                &a.admin_sig,
                None,
                0,
                now
            ),
            InfoResult::Applied
        );
        // chi era stato rimosso torna con un id nuovo: resta fuori, e `removed` non cambia
        b.status_in("dx", Status { uid: "ux2".into(), prev: vec!["ux".into()], ..Default::default() }, now);
        assert!(!b.members.contains_key("ux2") && b.removed == vec!["ux".to_string()]);
        let mut c = Group { code: "Q".into(), ..Default::default() };
        assert_eq!(
            c.apply_info(
                "uc",
                &b.admin,
                &b.name,
                &b.photo,
                &b.removed,
                b.info_at,
                &b.admin_pk,
                &b.admin_sig,
                None,
                0,
                now
            ),
            InfoResult::Applied
        );
        // gruppo di prima delle firme: l'amministratore che cambia id resta amministratore
        let mut old = Group { code: "Q".into(), admin: "uold".into(), ..Default::default() };
        old.status_in("dA", Status { uid: "unew".into(), prev: vec!["uold".into()], ..Default::default() }, now);
        assert_eq!(old.admin, "unew");
        let mut adm = Group { code: "Q".into(), admin: "unew".into(), info_at: now, ..Default::default() };
        adm.sign_current_info();
        assert_eq!(
            old.apply_info("uz", "unew", "N", "", &[], now, &adm.admin_pk, &adm.admin_sig, None, 0, now),
            InfoResult::Ignored,
            "firma su un nome diverso"
        );
        assert_eq!(
            old.apply_info("uz", &adm.admin, &adm.name, "", &[], now, &adm.admin_pk, &adm.admin_sig, None, 0, now),
            InfoResult::Applied
        );
        // da firmato, un «prev» non basta più a prendersi l'amministrazione
        old.status_in("dE", Status { uid: "uevil".into(), prev: vec!["unew".into()], ..Default::default() }, now);
        assert_eq!(old.admin, "unew");
    }

    #[test]
    fn pit_stops_stay_off_track_and_apart() {
        // sul rettilineo in basso dell'ovale: fuori, prima fila
        assert_eq!(pit_places(0, 2, &[0.0]), vec![(1.0, 0)]);
        // ovunque c'è un posto vicino alla pista
        for c in 0..circuits() {
            for i in 0..50 {
                let (_, level) = pit_places(c, 3, &[i as f64 / 50.0])[0];
                assert!(level < 4, "circuito {c}, frazione {i}/50");
            }
        }
        // tre in pausa nello stesso punto: tre posti diversi
        let p = pit_places(0, 3, &[0.1, 0.1, 0.1]);
        assert!(p[0] != p[1] && p[1] != p[2] && p[0] != p[2]);
    }

    #[test]
    fn user_id_changes_and_vanished_members() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 12).unwrap();
        let now = 1_000_000;
        let mut g = Group { code: "X".into(), admin: "d1".into(), removed: vec!["d9".into()], ..Default::default() };
        g.status_in("d1", Status { today: 100, day: "2026-11-12".into(), at: now, ..Default::default() }, now);
        // gruppo firmato: status.prev remoto non può riassegnare g.admin
        let mut signed = g.clone();
        signed.admin_pk = "00".repeat(32);
        let st = Status { uid: "u1".into(), prev: vec!["d1".into()], at: now + 1, ..Default::default() };
        signed.status_in("d1", st.clone(), now + 1);
        assert_eq!(signed.admin, "d1");
        // gruppo di prima delle firme: l'amministratore passa dall'id del dispositivo a quello
        // dell'utente come nelle versioni precedenti (altrimenti perderebbe il gruppo)
        g.status_in("d1", st, now + 1);
        assert_eq!(g.admin, "u1");
        // anche un utente non amministratore mantiene la migrazione dispositivi in members
        g.status_in("d2", Status { today: 50, day: "2026-11-12".into(), at: now, ..Default::default() }, now);
        g.status_in(
            "d2",
            Status { uid: "u2".into(), prev: vec!["d2".into()], at: now + 1, ..Default::default() },
            now + 1,
        );
        assert!(g.members.contains_key("u2") && !g.members.contains_key("d2"));
        // anche un rimosso resta rimosso sotto il nuovo id
        g.status_in("d9", Status { uid: "u9".into(), prev: vec!["d9".into()], ..Default::default() }, now);
        assert!(!g.members.contains_key("u9"));
        // anche quando la sua scheda arriva ripetuta da un altro
        let card = Card {
            dev: "d9".into(),
            seen: now,
            status: Status { uid: "u9".into(), prev: vec!["d9".into()], ..Default::default() },
        };
        assert!(!g.card_in(card, now + 100));
        assert!(!g.members.contains_key("u9"));
        // uno stato vecchio arrivato in ritardo non annulla quello nuovo
        g.status_in(
            "d1",
            Status { uid: "u1".into(), state: State::Studying, at: now - 5, ..Default::default() },
            now + 2,
        );
        assert_eq!(g.members["u1"].devices["d1"].status.at, now + 1);
        // chi sparisce mentre studia smette di contare (dopo la tolleranza della pista)
        let mut m = Member::default();
        m.update(
            "d1",
            Status { state: State::Studying, today: 60, day: "2026-11-12".into(), at: now, ..Default::default() },
            now,
        );
        let ck = |n: i64| Clock { now: n, today, day0: 0, week0: 0, month0: 0 };
        let (c, on) = combine(&m.device_list(&ck(now + 30)), &ck(now + 30));
        assert!(on && c.state == State::Studying && c.today == 90);
        let (c, on) = combine(&m.device_list(&ck(now + 4000)), &ck(now + 4000));
        assert!(!on);
        assert_eq!(c.today, 60);
        assert_eq!(c.state, State::Idle);
    }

    #[test]
    fn overlap_of_own_devices_is_removed_from_the_one_that_yields() {
        let tz = chrono::FixedOffset::east_opt(3600).unwrap();
        let mut log = StudyLog::default();
        let t0 = 1_800_000_000;
        // studio da t0 per 10 minuti a ×2; l'altro dispositivo era partito prima: cedono gli
        // ultimi 4 minuti
        log.add_span(t0, t0 + 600, "Quiz", &tz);
        log.add_points(t0, t0 + 600, 2.0, &tz);
        log.sub_span(t0 + 360, t0 + 600, 2.0, &tz);
        let day = Clock::new(t0, &tz).today;
        assert_eq!(log.day(day), 360);
        assert!((log.points(day)[0] - 720.0).abs() < 1e-6);
        // mai sotto zero
        log.sub_span(t0, t0 + 10_000, 2.0, &tz);
        assert_eq!(log.day(day), 0);
        assert!(log.points(day)[0] >= 0.0);
    }

    #[test]
    fn breaking_a_joined_focus_counts_the_points_of_the_other_device_once() {
        let tz = chrono::FixedOffset::east_opt(3600).unwrap();
        let now = 1_790_000_000;
        let key = Clock::new(now, &tz).today.format("%Y-%m-%d").to_string();
        // B studia (i punti sono suoi); A si è unito alla sua concentrazione
        let mut b = StudyLog::default();
        b.pts.insert(key.clone(), 100.0);
        b.focus_begin(now - 1800, now + 1800, 0.0);
        let mut a = StudyLog::default();
        a.set_other("b", b.own());
        a.focus_begin(now - 1800, now + 1800, 0.0);
        a.focus_alive(now);
        let lost = a.focus_break(now, 100.0, &tz);
        assert_eq!(lost, 25.0, "metà dei punti del blocco, a metà blocco");
        assert_eq!(a.combined().pts[&key], 75.0, "tolti dal totale di tutti i dispositivi");
        // B lo vede e chiude il suo blocco, senza un secondo malus
        b.set_other("a", a.own());
        let at = b.focus_broken_elsewhere().expect("rottura sull'altro dispositivo");
        b.focus_follow_break(at);
        assert!(b.focus.is_none());
        assert_eq!(b.combined().pts[&key], 75.0);
        assert_eq!(b.combined().debuff_until, now + DEBUFF_SECS);
        assert!(b.focus_broken_elsewhere().is_none());
    }

    #[test]
    fn breaking_focus_early_costs_points_and_halves_the_multiplier() {
        let tz = chrono::FixedOffset::east_opt(0).unwrap();
        let t0 = midnight(&tz, NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()) + 9 * 3600;
        let mut log = StudyLog::default();
        // blocco di 60 minuti, 1000 punti già fatti prima
        log.pts.insert("2026-12-01".into(), 1000.0);
        log.focus_begin(t0, t0 + 3600, 1000.0);
        // 15 minuti dopo: 1100 punti fatti nel blocco (×1,1 ecc.)
        log.pts.insert("2026-12-01".into(), 2100.0);
        assert!(log.focus_alive(t0 + 900));
        // rotto lì (rilevato più tardi): restano 3/4 del blocco → si perde 1100 × 0,5 × 0,75
        let lost = log.focus_break(t0 + 2000, 2100.0, &tz);
        assert_eq!(lost, 413.0);
        assert_eq!(log.pts["2026-12-01"], 2100.0 - 413.0);
        assert_eq!(log.debuff_until, t0 + 2000 + DEBUFF_SECS);
        assert!(log.focus.is_none());
        // il malus passa agli altri propri dispositivi
        let mut other = StudyLog::default();
        other.set_other("d1", log.own());
        assert_eq!(other.combined().debuff_until, t0 + 2000 + DEBUFF_SECS);
        // arrivato alla fine: niente malus
        let mut ok = StudyLog::default();
        ok.focus_begin(t0, t0 + 600, 0.0);
        ok.focus_alive(t0 + 600);
        assert_eq!(ok.focus_break(t0 + 700, 500.0, &tz), 0.0);
        assert_eq!(ok.debuff_until, 0);
    }

    #[test]
    fn focus_cut_by_an_app_update_is_not_a_break() {
        let t0 = 1_800_000_000;
        let mut log = StudyLog::default();
        log.focus_begin(t0, t0 + 3600, 0.0);
        // blocco tenuto da una versione senza il campo: spento all'aggiornamento
        assert!(log.focus_cut_by_update(t0 + 600, "0.2.2"));
        assert!(log.focus_stamp("0.2.2"));
        assert!(!log.focus_stamp("0.2.2"));
        // stessa versione: spento a forza, è una rottura
        assert!(!log.focus_cut_by_update(t0 + 600, "0.2.2"));
        // aggiornata durante il blocco
        assert!(log.focus_cut_by_update(t0 + 600, "0.2.3"));
        // finito (o quasi): niente da riprendere
        assert!(!log.focus_cut_by_update(t0 + 3580, "0.2.3"));
        // il campo resta facoltativo nel file
        let j = serde_json::to_string(&FocusBlock::default()).unwrap();
        assert!(!j.contains("app"));
        let b: FocusBlock = serde_json::from_str(r#"{"start":1,"until":2,"pts0":0,"alive":1}"#).unwrap();
        assert!(b.app.is_empty());
    }

    #[test]
    fn yellow_flag_scales_the_focus_bonus_by_the_part_of_the_block_done() {
        let tz = chrono::FixedOffset::east_opt(0).unwrap();
        let t0 = midnight(&tz, NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()) + 9 * 3600;
        let mut log = StudyLog::default();
        log.pts.insert("2026-12-01".into(), 2400.0);
        log.focus_begin(t0, t0 + 3600, 0.0);
        log.focus_bonus(1200.0);
        // «Termina» dopo 20 minuti di 60: un terzo del blocco
        log.focus_session(t0 + 1200, false);
        assert!(log.focus.as_ref().unwrap().yellow(t0 + 1300));
        log.focus_bonus(500.0); // dopo la bandiera gialla il bonus non conta più
        assert_eq!(log.focus_done(t0 + 3600, &tz), 800.0);
        assert_eq!(log.pts["2026-12-01"], 1600.0);
        // rientrato in pista prima della fine: niente ricalcolo
        let mut back = StudyLog::default();
        back.pts.insert("2026-12-01".into(), 2400.0);
        back.focus_begin(t0, t0 + 3600, 0.0);
        back.focus_bonus(1200.0);
        back.focus_session(t0 + 1200, false);
        back.focus_session(t0 + 1500, true);
        assert_eq!(back.focus_done(t0 + 3600, &tz), 0.0);
    }

    #[test]
    fn day_standings_rank_past_days_by_points_and_old_versions_by_seconds() {
        let tz = chrono::FixedOffset::east_opt(0).unwrap();
        let now = midnight(&tz, NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()) + 3600;
        let c = Clock::new(now, &tz);
        // ieri: Anna 1000 s ma con ×2 (2000 punti), Bea 1500 s senza punti (versione vecchia)
        let mut log = StudyLog::default();
        let y = midnight(&tz, c.today - Duration::days(1));
        log.add_span(y, y + 1000, "Quiz", &tz);
        log.add_points(y, y + 1000, 2.0, &tz);
        let anna = my_status("Anna", 0, State::Idle, &log, None, &c, true, ONE);
        assert_eq!(anna.hist.as_ref().unwrap().pts[1], 2000);
        let mut bea = Status { name: "Bea".into(), day: anna.day.clone(), at: now, ..Default::default() };
        bea.hist = Some(Hist { day: anna.day.clone(), secs: vec![0, 1500], ..Default::default() });
        let cleo = Status { name: "Cleo".into(), day: anna.day.clone(), at: now, ..Default::default() };
        let m = [("a", &anna), ("b", &bea), ("c", &cleo)];
        let r = day_standings(m.iter().copied(), &c, 1);
        let ids: Vec<&str> = r.iter().map(|x| x.0).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!((r[0].2, r[0].3), (2000.0, 1000));
        assert_eq!((r[1].2, r[1].3), (1500.0, 1500));
        // oggi ci sono tutti (dai numeri in diretta)
        assert_eq!(day_standings(m.iter().copied(), &c, 0).len(), 3);
    }

    #[test]
    fn clock_skew_does_not_freeze_or_inflate_live_points() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 12).unwrap();
        let ck = |n: i64| Clock { now: n, today, day0: 0, week0: 0, month0: 0 };
        let now = 1_000_000;
        let st = |at: i64, today: u64| Status {
            state: State::Studying,
            today,
            day: "2026-11-12".into(),
            at,
            mult: 2.0,
            pts: [today as f64 * 2.0, 0.0, 0.0, 0.0],
            ..Default::default()
        };
        // il suo orologio è 40 s avanti: senza correzione i punti resterebbero fermi 40 s
        let mut m = Member::default();
        m.update("d", st(now + 40, 100), now);
        let (c, _) = combine(&m.device_list(&ck(now + 10)), &ck(now + 10));
        assert_eq!(c.today, 110);
        assert!((points(&c, &ck(now + 10), Period::Today) - 220.0).abs() < 1e-6);
        // il suo orologio è 40 s indietro: senza correzione conterebbe 40 s in più
        let mut m = Member::default();
        m.update("d", st(now - 40, 100), now);
        let (c, _) = combine(&m.device_list(&ck(now + 10)), &ck(now + 10));
        assert_eq!(c.today, 110);
        // uno stato rimasto in coda (arrivato 60 s dopo) non sposta la stima tutta in una volta
        m.update("d", st(now - 40 + 20, 120), now + 20);
        m.update("d", st(now - 40 + 30, 130), now + 90);
        assert!(m.devices["d"].skew <= 40 + 3);
    }

    #[test]
    fn admin_survives_own_id_change_and_late_joiners_cannot_take_over() {
        let mut gs = Groups::default();
        gs.join("AAAA-BBBB-CCCC-DDDD", "Prova", 100);
        gs.active_mut().unwrap().admin = "d1".into();
        // l'amministratore imposta la password: il suo id cambia anche nei gruppi salvati
        gs.rename_user("d1", "u1");
        assert!(gs.active().unwrap().can_admin("u1"));
        // chi entra ora non sa ancora chi è l'amministratore, ma non può diventarlo
        let mut other = Groups::default();
        other.join("AAAA-BBBB-CCCC-DDDD", "", 200);
        let g = other.active().unwrap();
        assert!(!g.legacy() && !g.can_admin("u2"));
        // rientrare con un vecchio invito non cambia il nome
        gs.active_mut().unwrap().name = "Anatomia".into();
        gs.join("AAAABBBBCCCCDDDD", "Prova", 300);
        assert_eq!(gs.active().unwrap().name, "Anatomia");
        // un gruppo salvato da una versione precedente (senza joined_at) è «legacy»
        let old: Group = serde_json::from_str(r#"{"code":"X","name":"Vecchio"}"#).unwrap();
        assert!(old.legacy() && old.can_admin("chiunque"));
    }

    #[test]
    fn groups_follow_between_own_devices() {
        let mut phone = Groups::default();
        phone.join("AAAA-BBBB-CCCC-DDDD", "Larping University", 100);
        phone.groups[0].admin = "u1".into();
        phone.groups[0].photo = "p1".into();
        phone.groups[0].info_at = 100;
        let mut pc = Groups::default();
        // il computer riceve il gruppo che aveva solo il telefono
        assert!(pc.merge_own(&phone.refs(), &phone.left));
        assert_eq!(pc.groups.len(), 1);
        assert_eq!(pc.active, "AAAA-BBBB-CCCC-DDDD");
        assert_eq!(pc.groups[0].photo, "p1");
        // di nuovo: niente da cambiare
        assert!(!pc.merge_own(&phone.refs(), &phone.left));
        // foto e nome più recenti vincono
        pc.groups[0].photo = "p2".into();
        pc.groups[0].name = "LU".into();
        pc.groups[0].info_at = 200;
        assert!(phone.merge_own(&pc.refs(), &pc.left));
        assert_eq!((phone.groups[0].photo.as_str(), phone.groups[0].name.as_str()), ("p2", "LU"));
        // uscito dal telefono: esce anche dal computer, e non ritorna
        phone.leave_at("AAAA-BBBB-CCCC-DDDD", 300);
        assert!(pc.merge_own(&phone.refs(), &phone.left));
        assert!(pc.groups.is_empty());
        assert!(!phone.merge_own(&pc.refs(), &pc.left));
        assert!(phone.groups.is_empty());
        // rientrato dopo l'uscita: vale il nuovo ingresso
        phone.join("AAAA-BBBB-CCCC-DDDD", "LU", 400);
        assert!(pc.merge_own(&phone.refs(), &phone.left));
        assert_eq!(pc.groups.len(), 1);
    }

    #[test]
    fn study_time_adds_up_across_own_devices() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let mut phone = StudyLog::default();
        phone.add(day, 600);
        phone.pts.insert("2026-11-18".into(), 600.0);
        let mut pc = StudyLog::default();
        pc.add(day, 1200);
        pc.pts.insert("2026-11-18".into(), 1500.0);
        assert!(phone.set_other("pc", pc.own()));
        assert!(!phone.set_other("pc", pc.own()));
        let all = phone.combined();
        assert_eq!(all.day(day), 1800);
        assert_eq!(all.points(day)[0], 2100.0);
        // il registro proprio resta solo di questo dispositivo
        assert_eq!(phone.day(day), 600);
        // aggiornamento dall'altro: sostituisce, non somma due volte
        pc.add(day, 60);
        phone.set_other("pc", pc.own());
        assert_eq!(phone.combined().day(day), 1860);
    }

    fn keys_of(m: &GroupMsg) -> (u32, i64, Vec<crate::gate::KeyBox>, String) {
        match m {
            GroupMsg::Keys { epoch, at, boxes, sig } => (*epoch, *at, boxes.clone(), sig.clone()),
            _ => panic!("non è un messaggio di chiavi"),
        }
    }

    #[test]
    fn join_on_approval() {
        let now = 1_800_000_000;
        let code = "ABCD-EFGH-JKMN-PQRS";
        // l'amministratore crea il gruppo; il membro B c'è già e ha mandato la sua chiave
        let mut admin = Group { code: code.into(), admin: "ua".into(), info_at: now - 10, ..Default::default() };
        admin.sign_current_info();
        let mut b = Group { code: code.into(), admin_pk: admin.admin_pk.clone(), ..Default::default() };
        let bpk = b.my_pk();
        admin.note_member_key("ub", &bpk);
        // chiude il gruppo: chiave a B
        let keys = admin.rekey("ua", &[], now).expect("chiavi");
        assert!(admin.closed() && admin.epoch == 1 && admin.info_epoch == 1);
        let (e, at, boxes, sig) = keys_of(&keys);
        assert!(b.keys_in(e, at, &boxes, &sig, now));
        let st = Status { uid: "ub".into(), name: "Bea".into(), ..Default::default() };
        let sealed = b.seal(&Inner::Status { status: st.clone() }).unwrap();
        let GroupMsg::Sealed { epoch, data, .. } = &sealed else { panic!() };
        assert_eq!(admin.open(*epoch, data), Some(Inner::Status { status: st }));

        // C ha solo il codice: non legge i messaggi sigillati
        let mut c = Group { code: code.into(), admin_pk: admin.admin_pk.clone(), info_epoch: 1, ..Default::default() };
        assert!(c.needs_key() && c.open(*epoch, data).is_none());
        // chiede di entrare: in attesa finché l'amministratore non decide
        let GroupMsg::JoinReq { pk, uid, name, photo, at, sig } = c.join_req("uc", "Carlo", "", now).unwrap() else {
            panic!()
        };
        assert_eq!(admin.request_in(&pk, &uid, &name, &photo, at, &sig, now), RequestResult::Pending(true));
        assert_eq!(admin.request_in(&pk, &uid, &name, &photo, at, &sig, now), RequestResult::Pending(false));
        // una firma alterata o un nome diverso non passano
        assert_eq!(admin.request_in(&pk, &uid, "Altro", &photo, at, &sig, now), RequestResult::Ignored);
        // chi dichiara l'utente di B con un'altra chiave non riceve niente in automatico
        let mut fake = Group { code: code.into(), ..Default::default() };
        let GroupMsg::JoinReq { pk: fpk, uid: fuid, name: fname, photo: fphoto, at: fat, sig: fsig } =
            fake.join_req("ub", "Bea", "", now).unwrap()
        else {
            panic!()
        };
        assert_eq!(admin.request_in(&fpk, &fuid, &fname, &fphoto, fat, &fsig, now), RequestResult::Pending(true));
        admin.refuse(&fpk);
        assert_eq!(admin.request_in(&fpk, &fuid, &fname, &fphoto, fat, &fsig, now), RequestResult::Ignored);
        // accettato: riceve la chiave e legge
        let grant = admin.accept(&pk, now).unwrap();
        let (e, at, boxes, sig) = keys_of(&grant);
        // una consegna firmata da un'altra chiave non vale
        let (other_sk, _) = crate::gate::keypair();
        let forged = crate::gate::sign_boxes(&other_sk, code, e, at, &boxes).unwrap();
        assert!(!c.keys_in(e, at, &boxes, &forged, now));
        assert!(c.keys_in(e, at, &boxes, &sig, now));
        assert!(!c.needs_key() && c.open(*epoch, data).is_some());
        // la stessa consegna ripetuta non cambia niente
        assert!(!c.keys_in(e, at, &boxes, &sig, now));

        // l'amministratore toglie C: nuova chiave solo per chi resta
        admin.removed.push("uc".into());
        let rekey = admin.rekey("ua", &["uc".into()], now + 5).unwrap();
        let (e2, at2, boxes2, sig2) = keys_of(&rekey);
        assert_eq!(e2, 2);
        assert!(!c.keys_in(e2, at2, &boxes2, &sig2, now + 5));
        let s2 = admin.seal(&Inner::Msg { msg: GroupMsg::PhotoGet { hash: "h".into() } }).unwrap();
        let GroupMsg::Sealed { epoch: ep2, data: d2, .. } = &s2 else { panic!() };
        assert!(c.open(*ep2, d2).is_none());
        // C non riceve più la chiave in automatico: la sua richiesta torna all'amministratore
        let GroupMsg::JoinReq { pk, uid, name, photo, at, sig } = c.join_req("uc", "Carlo", "", now + 6).unwrap()
        else {
            panic!()
        };
        assert_eq!(admin.request_in(&pk, &uid, &name, &photo, at, &sig, now + 6), RequestResult::Pending(true));
        admin.refuse(&pk);
        // B era offline durante il cambio: richiede con la sua chiave e la riceve subito
        assert!(b.open(*ep2, d2).is_none());
        let GroupMsg::JoinReq { pk, uid, name, photo, at, sig } = b.join_req("ub", "Bea", "", now + 7).unwrap() else {
            panic!()
        };
        let RequestResult::Grant(g) = admin.request_in(&pk, &uid, &name, &photo, at, &sig, now + 7) else {
            panic!("chi era già membro riceve la chiave in automatico")
        };
        // la stessa richiesta riproposta dai relay (anche dopo un riavvio): non si rimanda
        let mut again: Group = serde_json::from_str(&serde_json::to_string(&admin).unwrap()).unwrap();
        assert_eq!(again.request_in(&pk, &uid, &name, &photo, at, &sig, now + 600), RequestResult::Ignored);
        assert_eq!(admin.request_in(&pk, &uid, &name, &photo, at, &sig, now + 600), RequestResult::Ignored);
        // una richiesta nuova (la chiave si è persa davvero) sì
        let GroupMsg::JoinReq { pk: p2, uid: u2, name: n2, photo: f2, at: a2, sig: s2 } =
            b.join_req("ub", "Bea", "", now + 9).unwrap()
        else {
            panic!()
        };
        assert!(matches!(again.request_in(&p2, &u2, &n2, &f2, a2, &s2, now + 600), RequestResult::Grant(_)));
        let (e3, at3, boxes3, sig3) = keys_of(&g);
        assert!(b.keys_in(e3, at3, &boxes3, &sig3, now + 7));
        assert!(b.open(*ep2, d2).is_some());
        // una consegna vecchia (epoca 1) non torna indietro
        let (e, at, boxes, sig) = keys_of(&keys);
        assert!(!b.keys_in(e, at, &boxes, &sig, now + 8) && b.epoch == 2);
    }

    #[test]
    fn bare_code_join_pins_admin_on_first_signed_info() {
        let now = 1_800_000_000;
        let code = "ABCD-EFGH-JKMN-PQRT";
        let mut admin = Group { code: code.into(), admin: "ua".into(), info_at: now - 10, ..Default::default() };
        admin.sign_current_info();
        admin.rekey("ua", &[], now).expect("chiavi");
        admin.info_at = now;
        admin.sign_current_info();
        // entra con il solo codice (senza &k=): la chiave dell'amministratore arriva con le
        // prime impostazioni firmate
        let mut gs = Groups::default();
        gs.join(code, "", now);
        let c = gs.active_mut().unwrap();
        assert!(c.admin_pk.is_empty());
        let res = c.apply_info(
            "uc",
            &admin.admin,
            &admin.name,
            &admin.photo,
            &admin.removed,
            admin.info_at,
            &admin.admin_pk,
            &admin.admin_sig,
            admin.circuit,
            admin.info_epoch,
            now,
        );
        assert_eq!(res, InfoResult::Applied);
        assert!(c.closed() && c.needs_key() && c.admin_pk == admin.admin_pk);
        let GroupMsg::JoinReq { pk, uid, name, photo, at, sig } = c.join_req("uc", "Carlo", "", now).unwrap() else {
            panic!()
        };
        assert_eq!(admin.request_in(&pk, &uid, &name, &photo, at, &sig, now), RequestResult::Pending(true));
        let (e, at, boxes, sig) = keys_of(&admin.accept(&pk, now).unwrap());
        assert!(c.keys_in(e, at, &boxes, &sig, now));
        assert!(!c.needs_key());
    }

    #[test]
    fn repo_snapshot_cannot_inject_approval_state() {
        let now = 1_800_000_000;
        let code = "ABCD-EFGH-JKMN-PQRU";
        let mut admin = Group { code: code.into(), admin: "ua".into(), info_at: now - 10, ..Default::default() };
        admin.sign_current_info();
        let (_, evil_pk) = crate::gate::keypair();
        let (evil_sk, _) = crate::gate::keypair();
        // firma vera delle impostazioni aperte, ma epoca, chiavi e membri aggiunti a mano
        let forged = GroupRef {
            code: code.into(),
            name: admin.name.clone(),
            admin: "ua".into(),
            admin_pk: admin.admin_pk.clone(),
            admin_sig: admin.admin_sig.clone(),
            info_at: admin.info_at,
            info_epoch: 3,
            key: "11".repeat(32),
            epoch: 3,
            my_sk: evil_sk.clone(),
            member_pks: [(evil_pk.clone(), "uevil".to_string())].into(),
            removed: vec!["ub".into()],
            joined_at: now - 100,
            ..Default::default()
        };
        let check = |g: &Group| {
            assert!(!g.closed(), "epoca non firmata");
            assert!(g.key.is_empty() && g.my_sk != evil_sk && g.epoch == 0);
            assert!(!g.member_pks.contains_key(&evil_pk), "nessuna chiave accettata in automatico");
            assert!(g.removed.is_empty());
        };
        // gruppo già presente
        let mut gs = Groups { groups: vec![admin.clone()], active: code.into(), ..Default::default() };
        gs.merge_from_repo(std::slice::from_ref(&forged), &BTreeMap::new(), now);
        check(&gs.groups[0]);
        // gruppo nuovo
        let mut fresh = Groups::default();
        assert!(fresh.merge_from_repo(std::slice::from_ref(&forged), &BTreeMap::new(), now));
        check(&fresh.groups[0]);
        // dai propri dispositivi chiave e membri passano
        let mut own = Groups::default();
        own.merge_own(&[forged], &BTreeMap::new());
        assert!(own.groups[0].member_pks.contains_key(&evil_pk) && !own.groups[0].key.is_empty());
    }

    #[test]
    fn closed_info_and_own_devices() {
        let now = 1_800_000_000;
        let mut admin = Group { code: "Q".into(), admin: "ua".into(), info_at: now - 10, ..Default::default() };
        admin.sign_current_info();
        admin.rekey("ua", &[], now).unwrap();
        // un membro vede che il gruppo è su approvazione; un'Info aperta non lo riapre
        let mut m = Group { code: "Q".into(), ..Default::default() };
        let r = m.apply_info(
            "um",
            &admin.admin,
            &admin.name,
            &admin.photo,
            &admin.removed,
            admin.info_at,
            &admin.admin_pk,
            &admin.admin_sig,
            admin.circuit,
            admin.info_epoch,
            now,
        );
        assert_eq!(r, InfoResult::Applied);
        assert!(m.closed() && m.needs_key());
        assert_eq!(
            m.apply_info("um", "ua", "Aperto", "", &[], now + 50, "", "", None, 0, now + 50),
            InfoResult::Ignored
        );
        // tra i propri dispositivi passano chiave e chiave personale; nel repository no
        let mut mine = Groups { groups: vec![admin.clone()], active: "Q".into(), ..Default::default() };
        let refs = mine.refs();
        assert!(!refs[0].key.is_empty() && !refs[0].my_sk.is_empty());
        let stripped = refs[0].clone().without_secrets();
        assert!(stripped.key.is_empty() && stripped.my_sk.is_empty() && stripped.admin_sk.is_empty());
        let mut other = Groups { groups: vec![Group { code: "Q".into(), ..Default::default() }], ..Default::default() };
        other.merge_own(&refs, &BTreeMap::new());
        assert_eq!(other.groups[0].key, admin.key);
        assert_eq!(other.groups[0].admin_pk, admin.admin_pk);
        // un riferimento con un'altra chiave di amministratore, non firmato da quella in uso, non la sostituisce
        let mut forged = refs[0].clone();
        let (_, fpk) = crate::gate::keypair();
        forged.admin_pk = fpk;
        forged.info_at += 100;
        forged.name = "Preso".into();
        mine.merge_own(&[forged], &BTreeMap::new());
        assert_eq!(mine.groups[0].admin_pk, admin.admin_pk);
        assert_ne!(mine.groups[0].name, "Preso");
    }

    #[test]
    fn invite_pinning_blocks_tofu_and_unsigned_info_on_new_join() {
        let now = 2_000_000;
        let (real_sk, real_pk) = new_admin_keypair();
        let (evil_sk, evil_pk) = new_admin_keypair();
        let code = "AAAA-BBBB-CCCC-DDDD";
        let link = invite_link_pinned(code, "Anatomia", &real_pk);
        let (parsed_code, parsed_name, parsed_pk) = parse_invite_full(&link).unwrap();
        assert_eq!(
            (parsed_code.as_str(), parsed_name.as_str(), parsed_pk.as_str()),
            (code, "Anatomia", real_pk.as_str())
        );

        let mut gs = Groups::default();
        gs.join_with_pk(&parsed_code, &parsed_name, &parsed_pk, now);
        let g = gs.active_mut().unwrap();
        assert_eq!(g.admin_pk, real_pk);

        // Un altro membro non può fare TOFU né inviare Info non firmato
        let evil_sig = sign_info(code, "uevil", "Hijack", "", &[], now + 1, None, 0, &evil_sk).unwrap();
        assert_eq!(
            g.apply_info("me", "uevil", "Hijack", "", &[], now + 1, &evil_pk, &evil_sig, None, 0, now + 1),
            InfoResult::Ignored
        );
        assert_eq!(
            g.apply_info("me", "uevil", "Hijack", "", &[], now + 1, "", "", None, 0, now + 1),
            InfoResult::Ignored
        );

        // Il vero amministratore viene accettato
        let real_sig = sign_info(code, "ureal", "Anatomia", "", &[], now + 2, None, 0, &real_sk).unwrap();
        assert_eq!(
            g.apply_info("me", "ureal", "Anatomia", "", &[], now + 2, &real_pk, &real_sig, None, 0, now + 2),
            InfoResult::Applied
        );

        // Anche senza &k=, un nuovo join (joined_at > 0) rifiuta Info non firmati
        let mut bare = Groups::default();
        bare.join(code, "Anatomia", now);
        assert_eq!(
            bare.active_mut().unwrap().apply_info("me", "uevil", "X", "", &[], now + 1, "", "", None, 0, now + 1),
            InfoResult::Ignored
        );
    }

    #[test]
    fn future_status_and_prev_hijack_and_member_flood_are_blocked() {
        let now = 2_000_000;
        let mut g = Group { code: "G".into(), joined_at: now, ..Default::default() };
        g.status_in(
            "d_alice",
            Status { uid: "u_alice".into(), name: "Alice".into(), today: 3600, at: now, ..Default::default() },
            now,
        );

        // Un attaccante non può rubare il dispositivo/punteggio di Alice con status.prev
        g.status_in(
            "d_evil",
            Status { uid: "u_evil".into(), prev: vec!["u_alice".into()], at: now + 1, ..Default::default() },
            now + 1,
        );
        assert!(g.members.contains_key("u_alice"), "u_alice non deve essere rubato via prev");
        assert!(!g.members["u_evil"].devices.contains_key("d_alice"));

        // Una Card con status.at nel futuro viene rifiutata
        assert!(!g.card_in(
            Card {
                dev: "d_alice".into(),
                seen: now,
                status: Status { uid: "u_alice".into(), name: "FORGED".into(), at: now + 99999, ..Default::default() }
            },
            now + 10
        ));
        assert_eq!(g.members["u_alice"].devices["d_alice"].status.name, "Alice");

        // Una Card legittima viene sempre sovrascritta da uno status dal vivo
        assert!(g.card_in(
            Card {
                dev: "d_bob".into(),
                seen: now - 60,
                status: Status { uid: "u_bob".into(), name: "CardBob".into(), at: now + 100, ..Default::default() }
            },
            now
        ));
        g.status_in(
            "d_bob",
            Status { uid: "u_bob".into(), name: "LiveBob".into(), at: now + 5, ..Default::default() },
            now + 5,
        );
        assert_eq!(g.members["u_bob"].devices["d_bob"].status.name, "LiveBob");

        // Cardinalità membri limitata a MAX_GROUP_MEMBERS
        for i in 0..(MAX_GROUP_MEMBERS + 50) {
            let id = format!("u_flood_{i}");
            let _ = g.card_in(
                Card {
                    dev: format!("d_{i}"),
                    seen: now - 60,
                    status: Status { uid: id, at: now, ..Default::default() },
                },
                now,
            );
        }
        assert!(g.members.len() <= MAX_GROUP_MEMBERS);
    }

    #[test]
    fn merge_own_and_repo_preserve_pinned_admin_and_strip_admin_sk() {
        let now = 2_000_000;
        let (real_sk, real_pk) = new_admin_keypair();
        let (evil_sk, evil_pk) = new_admin_keypair();
        let mut gs = Groups::default();
        gs.join_with_pk("AAAA-BBBB-CCCC-DDDD", "Anatomia", &real_pk, now);
        gs.groups[0].admin = "ureal".into();
        gs.groups[0].info_at = now;
        gs.groups[0].admin_sig =
            sign_info("AAAA-BBBB-CCCC-DDDD", "ureal", "Anatomia", "", &[], now, None, 0, &real_sk).unwrap();

        let bad_ref = GroupRef {
            code: "AAAA-BBBB-CCCC-DDDD".into(),
            name: "Evil".into(),
            admin: "uevil".into(),
            admin_pk: evil_pk.clone(),
            admin_sk: evil_sk.clone(),
            admin_sig: "00".repeat(64),
            info_at: now + 100,
            joined_at: now,
            ..Default::default()
        };
        assert!(!gs.merge_own(std::slice::from_ref(&bad_ref), &BTreeMap::new()));
        assert_eq!(gs.groups[0].admin_pk, real_pk);
        assert!(gs.groups[0].admin_sk.is_empty());

        // Dal repository: admin_sk viene sempre ignorata anche su un gruppo nuovo, e left futuro viene limitato
        let new_ref = GroupRef {
            code: "EEEE-FFFF-2222-3333".into(),
            name: "Nuovo".into(),
            admin: "uevil".into(),
            admin_pk: evil_pk,
            admin_sk: evil_sk,
            info_at: now,
            joined_at: now,
            ..Default::default()
        };
        let mut bad_left = BTreeMap::new();
        bad_left.insert("ZZZZ-2222-3333-4444".into(), i64::MAX / 2);
        assert!(gs.merge_from_repo(&[new_ref], &bad_left, now));
        assert!(gs.groups.iter().find(|g| g.code == "EEEE-FFFF-2222-3333").unwrap().admin_sk.is_empty());
        assert!(gs.left["ZZZZ-2222-3333-4444"] <= now + MAX_INFO_SKEW);
    }
}

#[cfg(test)]
mod fuzz {
    use super::*;

    /// Stati di gruppo da membri ostili o versioni future: valori estremi, NaN, liste enormi,
    /// date assurde. Dalla ricezione fino a classifica, calendario e combinazione tra
    /// dispositivi: mai un panico, mai punti infiniti o NaN in classifica.
    #[test]
    fn hostile_group_statuses_never_panic_or_make_nan_points() {
        let mut rng = fastrand::Rng::with_seed(11);
        let now = 1_800_000_000i64;
        let tz = chrono::Utc;
        let c = Clock::new(now, &tz);
        let f32s = [0.0f32, -1.0, 1.0, 5.0, 1e30, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX];
        let i64s = [0i64, -1, 1, now, now + 1, now - 86_400, i64::MIN, i64::MAX, now + 1_000_000];
        let u64s = [0u64, 1, 3600, u64::MAX, u64::MAX / 2];
        let days = ["", "2026-12-02", "2027-01-15", "1970-01-01", "9999-12-31", "non-una-data", "2026-02-30"];
        let mut g = Group::default();
        for k in 0..3000u32 {
            let pick = |rng: &mut fastrand::Rng, n: usize| rng.usize(0..n);
            let mut st = Status {
                name: "x".repeat(pick(&mut rng, 200)),
                uid: format!("u{}", rng.u32(0..40)),
                day: days[pick(&mut rng, days.len())].into(),
                at: i64s[pick(&mut rng, i64s.len())],
                today: u64s[pick(&mut rng, u64s.len())],
                week: u64s[pick(&mut rng, u64s.len())],
                month: u64s[pick(&mut rng, u64s.len())],
                total: u64s[pick(&mut rng, u64s.len())],
                mult: f32s[pick(&mut rng, f32s.len())],
                level: f32s[pick(&mut rng, f32s.len())],
                plan: f32s[pick(&mut rng, f32s.len())],
                since: i64s[pick(&mut rng, i64s.len())],
                pit_since: i64s[pick(&mut rng, i64s.len())],
                chute_until: i64s[pick(&mut rng, i64s.len())],
                short_until: i64s[pick(&mut rng, i64s.len())],
                focus_until: i64s[pick(&mut rng, i64s.len())],
                pits: (0..pick(&mut rng, 300)).map(|_| rng.u64(..)).collect(),
                ..Default::default()
            };
            st.state = [State::Idle, State::Studying, State::Pause][pick(&mut rng, 3)];
            st.pts = [0.0; 4]
                .map(|_| [f64::NAN, f64::INFINITY, -1e300, 1e300, 0.0, 10.0, f64::NEG_INFINITY][rng.usize(0..7)]);
            if rng.bool() {
                let n = pick(&mut rng, 200);
                st.hist = Some(Hist {
                    day: days[pick(&mut rng, days.len())].into(),
                    secs: (0..n).map(|_| [0, u32::MAX, rng.u32(..)][rng.usize(0..3)]).collect(),
                    what: (0..pick(&mut rng, 60))
                        .map(|_| {
                            (0..pick(&mut rng, 40)).map(|_| ("y".repeat(pick(&mut rng, 300)), rng.u32(..))).collect()
                        })
                        .collect(),
                    pts: (0..pick(&mut rng, 200)).map(|_| rng.u32(..)).collect(),
                    neg: (0..pick(&mut rng, 200)).map(|_| rng.u32(..)).collect(),
                });
            }
            g.status_in(&format!("d{}", k % 50), st, now);
            if k % 50 == 0 {
                let views: Vec<(String, Status)> =
                    g.members.iter().map(|(id, m)| (id.clone(), combine(&m.device_list(&c), &c).0)).collect();
                for p in [Period::Today, Period::Week, Period::Month, Period::Total] {
                    let v = standings(views.iter().map(|(id, s)| (id.as_str(), s)), &c, p);
                    for (_, s) in &v {
                        let x = points(s, &c, p);
                        assert!(!x.is_nan(), "punti NaN in classifica");
                    }
                }
                for i in 0..HIST_DAYS {
                    for (_, _, pts, _) in day_standings(views.iter().map(|(id, s)| (id.as_str(), s)), &c, i) {
                        assert!(pts.is_finite() && pts >= 0.0);
                    }
                }
                for (_, s) in &views {
                    let _ = live_pts(s, &c);
                    let _ = frozen(s, now - 100, &c);
                    if let Some(h) = &s.hist {
                        assert!(h.secs.len() <= HIST_DAYS && h.pts.len() <= HIST_DAYS);
                    }
                }
            }
        }
        assert!(g.members.len() <= MAX_GROUP_MEMBERS);
    }

    #[test]
    fn sess_close_orphan_uses_last_seg_end_and_sess_begin_closes_it() {
        let mut log = StudyLog::default();
        assert!(!log.sess_close_orphan(2000));
        // caso reale B6b: sessione aperta a 1000 con tratti fino a 1121, chiusa molto dopo (1500)
        log.sess_begin(1000);
        log.add_seg(1000, 1121, "Quiz", 1.0, 0.0, &chrono::Utc);
        assert!(log.own().sessions.is_empty());
        assert!(log.sess_close_orphan(1500));
        assert!(log.sess.is_none());
        assert_eq!(log.own().sessions, vec![(1000, 1121)]);
        // sess_begin chiude difensivamente una sessione orfana senza usare `now`
        log.sess_begin(2000);
        log.add_seg(2000, 2050, "Quiz", 1.0, 0.0, &chrono::Utc);
        log.sess_begin(3000);
        assert_eq!(log.own().sessions, vec![(1000, 1121), (2000, 2050)]);
        // sessione orfana senza tratti: scartata
        assert!(log.sess_close_orphan(3100));
        assert_eq!(log.own().sessions, vec![(1000, 1121), (2000, 2050)]);
    }

    #[test]
    fn own_skew_snaps_confirms_jump_and_shifts_without_stop() {
        let mut sk = OwnSkew::default();
        assert_eq!(sk.secs(), 0);
        assert!(!sk.fresh(1000, 60));
        // primo campione: aggancia subito (-180 s: mittente avanti di 3 min)
        assert_eq!(sk.update(1_000_000, 1_180_000), -180);
        assert!(sk.fresh(1000, 20));
        // arrotondamento simmetrico: +400 ms -> 0 s, -400 ms -> 0 s, +600 ms -> +1 s
        let mut sr = OwnSkew::default();
        assert_eq!(sr.update(1_000_400, 1_000_000), 0);
        let mut sr2 = OwnSkew::default();
        assert_eq!(sr2.update(1_000_000, 1_000_400), 0);
        let mut sr3 = OwnSkew::default();
        assert_eq!(sr3.update(1_000_600, 1_000_000), 1);
        // salto verso l'alto > 15 s (mittente spostato indietro a -240 s -> skew +240 s):
        // richiede 2 campioni live consecutivi concordi entro 5 s
        assert_eq!(sk.update(1_005_000, 765_000), -180);
        assert_eq!(sk.update(1_010_000, 770_000), 240);
        // dopo gap >20 s uno scatto verso il basso (-180 < 240) aggancia subito e resta settled
        assert_eq!(sk.update(1_100_000, 1_280_000), -180);
        assert!(sk.fresh(1_100, 60));
        assert!(sk.settled(1_100, 60));
        // orologio locale andato indietro (`now < live_at`): non è più fresco e aggancia subito
        assert!(!sk.fresh(1_050, 60));
        assert_eq!(sk.update(1_050_000, 1_230_000), -180);
        assert!(sk.fresh(1_050, 20));
        let mut sk_jump = OwnSkew::default();
        assert_eq!(sk_jump.update(1_000_000, 1_000_000), 0);
        assert!(!sk_jump.fresh(800, 60));
        assert_eq!(sk_jump.update(800_000, 760_000), 40);
        assert!(!sk_jump.settled(800, 60));

        let st = Status {
            at: 2000,
            at_ms: 2_000_250,
            since: 1800,
            pit_since: 1850,
            focus_until: 2400,
            chute_until: 2500,
            short_until: 2400,
            stop: 1234, // token esatto del destinatario: MAI shiftato
            spans: vec![(1500, 1700), (0, 100)],
            ..Default::default()
        };
        let sh = shift_status(&st, -180);
        assert_eq!(sh.at, 1820);
        assert_eq!(sh.at_ms, 1_820_250);
        assert_eq!(sh.since, 1620);
        assert_eq!(sh.pit_since, 1670);
        assert_eq!(sh.focus_until, 2220);
        assert_eq!(sh.chute_until, 2320);
        assert_eq!(sh.short_until, 2220);
        assert_eq!(sh.stop, 1234);
        assert_eq!(sh.spans, vec![(1320, 1520), (0, 100)]);
    }

    #[test]
    fn overlap_undo_with_clock_skew_plus_180_and_minus_240() {
        // Caso +180 s: l'orologio di `dev` è avanti di 180 s (skew = -180 s)
        let mut me = StudyLog::default();
        me.sess_begin(1_020);
        me.add_seg(1_020, 1_200, "Quiz", 1.0, 0.0, &chrono::Utc);
        me.sess_end(1_200);
        // nel suo orologio, `dev` ha studiato 1180..1380 (= 1000..1200 locale)
        let mut sk = OwnSkew::default();
        let skew = sk.update(2_000_000, 2_180_000);
        assert_eq!(skew, -180);
        let shifted = shift_status(&Status { spans: vec![(1_180, 1_380)], ..Default::default() }, skew);
        let (a, b) = shifted.spans[0];
        let cut = me.overlap_undo("dev", "me", a, b, &chrono::Utc);
        assert_eq!(cut, 180);
        assert_eq!(me.days.values().sum::<u64>(), 0);
        // idempotente: ripeterla non toglie altro
        assert_eq!(me.overlap_undo("dev", "me", a, b, &chrono::Utc), 0);

        // Caso -240 s: l'orologio di `dev` è indietro di 240 s (skew = +240 s)
        let mut me2 = StudyLog::default();
        me2.sess_begin(1_020);
        me2.add_seg(1_020, 1_200, "Quiz", 1.0, 0.0, &chrono::Utc);
        me2.sess_end(1_200);
        let mut sk2 = OwnSkew::default();
        let skew2 = sk2.update(2_000_000, 1_760_000);
        assert_eq!(skew2, 240);
        let shifted2 = shift_status(&Status { spans: vec![(760, 960)], ..Default::default() }, skew2);
        let (a2, b2) = shifted2.spans[0];
        let cut2 = me2.overlap_undo("dev", "me", a2, b2, &chrono::Utc);
        assert_eq!(cut2, 180);
        assert_eq!(me2.days.values().sum::<u64>(), 0);
        // idempotente: ripeterla non toglie altro
        assert_eq!(me2.overlap_undo("dev", "me", a2, b2, &chrono::Utc), 0);
    }

    #[test]
    fn own_skew_rejects_stale_and_burst_and_confirms_real_jumps() {
        // 1) frame stantio dopo gap >20 s / 600 s (+36 s / +600 s) non cambia skew_ms e unsettles
        let mut sk = OwnSkew::default();
        assert_eq!(sk.update(1_000_000, 1_000_000), 0);
        assert!(sk.settled(1_000, 60));
        assert_eq!(sk.update(1_065_000, 1_029_000), 0);
        assert!(!sk.settled(1_065, 60));
        assert_eq!(sk.update(1_600_000, 1_000_000), 0);
        assert!(!sk.settled(1_600, 60));
        // frame normale successivo: torna settled con skew_ms == 0
        assert_eq!(sk.update(1_605_000, 1_605_000), 0);
        assert!(sk.settled(1_605, 60));

        // 2) raffica di frame bufferizzati a 1 ms (+600 s, +590 s, +588 s) non conferma il salto
        let mut sb = OwnSkew::default();
        assert_eq!(sb.update(1_000_000, 1_000_000), 0);
        assert_eq!(sb.update(1_065_000, 465_000), 0);
        assert_eq!(sb.update(1_065_001, 475_001), 0);
        assert_eq!(sb.update(1_065_002, 477_002), 0);
        assert!(!sb.settled(1_065, 60));

        // 3) primo campione positivo grande (+180 s): secs() == 180 subito, settled() == false
        //    finché un secondo campione coerente >=5 s dopo porta settled() == true
        let mut sp = OwnSkew::default();
        assert_eq!(sp.update(1_000_000, 820_000), 180);
        assert!(!sp.settled(1_000, 60));
        assert_eq!(sp.update(1_004_000, 824_000), 180);
        assert!(!sp.settled(1_004, 60));
        assert_eq!(sp.update(1_005_000, 825_000), 180);
        assert!(sp.settled(1_005, 60));

        // 4) salto verso l'alto genuino dopo gap >20 s confermato al 2° campione distanziato
        let mut sg = OwnSkew::default();
        assert_eq!(sg.update(1_000_000, 1_000_000), 0);
        assert_eq!(sg.update(1_040_000, 860_000), 0);
        assert!(!sg.settled(1_040, 60));
        assert_eq!(sg.update(1_045_000, 865_000), 180);
        assert!(sg.settled(1_045, 60));
    }

    #[test]
    fn dec_handles_multibyte_after_percent() {
        assert_eq!(dec("100%€"), "100%€");
        assert_eq!(dec("%à"), "%à");
        assert_eq!(dec("a+b%20c"), "a b c");
    }

    #[test]
    fn restore_end_cases() {
        let t = 1_000_000;
        // app chiusa a 55 s su un blocco di 5 min, riaperta 10 min dopo (A2/A3): solo fino alla scadenza
        assert_eq!(restore_end(t + 55, t + 600, t + 300, true), Some(t + 300));
        // riaperta prima della scadenza, o subito dopo un riavvio breve: si riprende
        assert_eq!(restore_end(t + 55, t + 200, t + 300, true), None);
        assert_eq!(restore_end(t + 290, t + 320, t + 300, true), None);
        // chiusa quando il blocco era già scaduto: niente di più dell'ultimo salvataggio
        assert_eq!(restore_end(t + 900, t + 1800, t + 300, true), Some(t + 900));
        // senza blocco: come prima, solo dopo 6 ore
        assert_eq!(restore_end(t, t + 3600, 0, true), None);
        assert_eq!(restore_end(t, t + MAX_RUN, 0, true), Some(t));
        assert_eq!(restore_end(0, t, t, true), None);
        // al pit stop `since` è l’inizio della sosta: un riavvio breve dopo la scadenza non chiude
        assert_eq!(restore_end(t + 400, t + 1000, t + 300, false), None);
        assert_eq!(restore_end(t + 400, t + 2101, t + 300, false), Some(t + 400));
    }

    #[test]
    fn classify_study_gap_cases() {
        let tz = chrono::Utc;
        let t0 =
            chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap().and_hms_opt(10, 0, 0).unwrap().and_utc().timestamp();
        // senza concentrazione
        assert_eq!(classify_study_gap(t0, t0 + 3600, 0, &tz), GapAction::Keep(t0 + 3600));
        assert_eq!(classify_study_gap(t0, t0 + 2 * 3600, 0, &tz), GapAction::AskStop(t0 + 2 * 3600));
        assert_eq!(classify_study_gap(t0, t0 + 6 * 3600, 0, &tz), GapAction::Abandon(t0));
        let late = t0 + 13 * 3600; // 23:00
        assert_eq!(classify_study_gap(late, late + 2 * 3600, 0, &tz), GapAction::Abandon(late));
        // con concentrazione
        assert_eq!(classify_study_gap(t0, t0 + 3 * 3600, t0 + 4 * 3600, &tz), GapAction::Keep(t0 + 3 * 3600));
        assert_eq!(classify_study_gap(t0, t0 + 3 * 3600, t0 + 3600, &tz), GapAction::Abandon(t0 + 3600));
        assert_eq!(classify_study_gap(t0, t0 + 6 * 3600, t0 + 8 * 3600, &tz), GapAction::Abandon(t0));
    }

    #[test]
    fn repair_phantom_flushes_surgical_and_idempotent() {
        let tz = chrono::Utc;
        let mut log = StudyLog::default();
        // 27 dic: sessione con buco >60 s seguita da flush fantasma esatto da 21600 s
        let d27 =
            chrono::NaiveDate::from_ymd_opt(2026, 12, 27).unwrap().and_hms_opt(8, 0, 0).unwrap().and_utc().timestamp();
        log.sess_begin(d27);
        log.add_seg(d27, d27 + 60, "Studio", 1.0, 0.0, &tz);
        log.add_seg(d27 + 7200, d27 + 7200 + MAX_RUN, "Studio", 1.0, 0.0, &tz);
        log.sess_end(d27 + 7200 + MAX_RUN);
        // 28 dic: buco + flush fantasma + coda reale 53 s + altro segmento
        let d28 =
            chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap().and_hms_opt(8, 0, 0).unwrap().and_utc().timestamp();
        log.sess_begin(d28);
        log.add_seg(d28, d28 + 30, "Diritto pubblico", 1.0, 0.0, &tz);
        log.add_seg(d28 + 7200, d28 + 7200 + MAX_RUN + 53, "Diritto pubblico", 1.0, 0.0, &tz);
        log.sess_end(d28 + 7200 + MAX_RUN + 53);
        // 22 nov (già uscito da past): 21620 s non deve essere toccato
        log.days.insert("2026-11-22".into(), 21_620);
        // 20 nov (già uscito da past): esattamente 21600 s in una sola attività -> Pass 2 rimuove
        log.days.insert("2026-11-20".into(), MAX_RUN as u64);
        log.what.insert("2026-11-20".into(), [("Studio".into(), MAX_RUN as u64)].into_iter().collect());

        let cut = log.repair_phantom_flushes(&tz);
        assert_eq!(cut, 3 * MAX_RUN as u64);
        assert_eq!(log.days.get("2026-12-27").copied(), Some(60));
        assert_eq!(log.days.get("2026-12-28").copied(), Some(83));
        assert_eq!(log.days.get("2026-11-22").copied(), Some(21_620));
        assert!(!log.days.contains_key("2026-11-20"));
        assert_eq!(log.repair_ver, 1);
        // idempotente
        assert_eq!(log.repair_phantom_flushes(&tz), 0);
    }

    #[test]
    fn repair_phantom_flushes_midnight_chain_and_tail() {
        let tz = chrono::FixedOffset::east_opt(0).unwrap();
        let d0 = tz.with_ymd_and_hms(2026, 12, 27, 0, 0, 0).unwrap().timestamp();
        let d1 = d0 + 86_400;
        // sessione reale di 60 s, poi buco di 2 h, poi flush fantasma da 21600 s a cavallo della mezzanotte
        // (10000 s il 27 dic + 11600 s il 28 dic), poi coda reale di 300 s con g.start == cut_until
        let s1 = d1 - 10_000;
        let mut log = StudyLog::default();
        log.sess_begin(s1 - 7260);
        log.add_seg(s1 - 7260, s1 - 7200, "Studio", 1.0, 0.0, &tz);
        log.add_seg(s1, d1, "Studio", 1.0, 0.0, &tz);
        // segmenti separati come dopo un cambio di moltiplicatore alla mezzanotte / dopo cut_until
        log.add_span(d1, s1 + MAX_RUN, "Studio", &tz);
        log.add_points(d1, s1 + MAX_RUN, 1.0, &tz);
        log.sess.as_mut().unwrap().segs.push(StudySeg {
            start: d1,
            end: s1 + MAX_RUN,
            mult: 1.0,
            what: "Studio".into(),
            bonus: 0.0,
            exam: String::new(),
        });
        log.add_span(s1 + MAX_RUN, s1 + MAX_RUN + 300, "Studio", &tz);
        log.add_points(s1 + MAX_RUN, s1 + MAX_RUN + 300, 1.0, &tz);
        log.sess.as_mut().unwrap().segs.push(StudySeg {
            start: s1 + MAX_RUN,
            end: s1 + MAX_RUN + 300,
            mult: 1.0,
            what: "Studio".into(),
            bonus: 30.0,
            exam: String::new(),
        });
        let cut = log.repair_phantom_flushes(&tz);
        assert_eq!(cut, MAX_RUN as u64);
        assert_eq!(log.days.get("2026-12-27").copied(), Some(60));
        assert_eq!(log.days.get("2026-12-28").copied(), Some(300));
        let segs = &log.sess.as_ref().unwrap().segs;
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[1].start, s1 + MAX_RUN);
        assert_eq!(segs[1].end, s1 + MAX_RUN + 300);
        assert!((segs[1].bonus - 30.0).abs() < 1e-9);
        assert!(segs[0].end <= segs[1].start);
    }

    #[test]
    fn repair_phantom_flushes_normal_multi_seg_untouched() {
        let tz = chrono::FixedOffset::east_opt(0).unwrap();
        let d0 = tz.with_ymd_and_hms(2026, 12, 27, 0, 0, 0).unwrap().timestamp();
        let mut log = StudyLog::default();
        log.sess_begin(d0 + 3600);
        log.add_seg(d0 + 3600, d0 + 4800, "Studio", 1.0, 0.0, &tz);
        log.add_seg(d0 + 5000, d0 + 6200, "Quiz", 1.2, 10.0, &tz);
        log.sess_end(d0 + 6500);
        let cut = log.repair_phantom_flushes(&tz);
        assert_eq!(cut, 0);
        assert_eq!(log.days.get("2026-12-27").copied(), Some(2400));
        assert_eq!(log.past[0].start, d0 + 3600);
        assert_eq!(log.past[0].end, d0 + 6500);
    }

    #[test]
    fn dedup_historical_twin_deterministic_and_safe() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let mut me = StudyLog::default();
        for (d, s) in [
            ("2026-12-28", 5000),
            ("2026-12-27", 4000),
            ("2026-12-24", 6691),
            ("2026-12-23", 10380),
            ("2026-12-22", 12916),
            ("2026-11-30", 6743),
            ("2026-11-29", 9646),
            ("2026-11-28", 3600),
        ] {
            me.days.insert(d.into(), s);
        }
        let other = DevLog {
            days: [
                ("2026-12-28".into(), 5000),
                ("2026-12-27".into(), 4000),
                ("2026-12-24".into(), 6697),
                ("2026-12-23".into(), 10369),
                ("2026-12-22".into(), 12906),
                ("2026-11-30".into(), 6756),
                ("2026-11-29".into(), 5544),
                ("2026-11-28".into(), 3600),
            ]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        me.others.insert("dev-a".into(), other);
        // device minore non toglie nulla
        assert_eq!(me.dedup_historical_twin("dev-z", "dev-a", today), 0);
        // device maggiore toglie solo i 4 giorni quasi identici >48h e non multipli di 300
        let cut = me.dedup_historical_twin("dev-a", "dev-b", today);
        assert_eq!(cut, 6691 + 10380 + 12916 + 6743);
        assert!(me.days.contains_key("2026-12-28"));
        assert!(me.days.contains_key("2026-12-27"));
        assert!(me.days.contains_key("2026-11-29"));
        assert!(me.days.contains_key("2026-11-28"));
        assert!(!me.days.contains_key("2026-12-24"));
        // idempotente
        assert_eq!(me.dedup_historical_twin("dev-a", "dev-b", today), 0);
    }

    #[test]
    fn repair_phantom_with_twin_post_48h_and_idempotent() {
        let today = chrono::NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        let mut me = StudyLog::default();
        assert!(me.init_repair_cutoff(today));
        assert!(!me.init_repair_cutoff(today + Duration::days(1)));
        me.days.insert("2026-12-28".into(), 25_600);
        me.pts.insert("2026-12-28".into(), 94_086.0);
        me.what.insert(
            "2026-12-28".into(),
            [
                ("Quiz · Errori da rivedere".into(), 21_653),
                ("Diritto pubblico".into(), 2_853),
                ("Flashcard".into(), 463),
            ]
            .into_iter()
            .collect(),
        );
        me.by_exam.insert("2026-12-28".into(), [("Diritto pubblico".into(), 25_600)].into_iter().collect());
        let other = DevLog { days: [("2026-12-28".into(), 3_863)].into_iter().collect(), ..Default::default() };
        me.others.insert("8a22".into(), other);

        let cut = me.repair_phantom_with_twin("8a22");
        assert_eq!(cut, MAX_RUN as u64);
        assert_eq!(me.days.get("2026-12-28").copied(), Some(4_000));
        assert_eq!(me.what["2026-12-28"].get("Quiz · Errori da rivedere").copied(), Some(53));
        assert!(me.by_exam["2026-12-28"].values().sum::<u64>() <= 4_000);
        let expected_pts = 94_086.0 - 94_086.0 * (21_600.0 / 25_600.0);
        assert!((me.pts["2026-12-28"] - expected_pts).abs() < 1e-6);
        assert!(me.suspect_handled.contains("2026-12-28"));
        // idempotente
        assert_eq!(me.repair_phantom_with_twin("8a22"), 0);
        assert_eq!(me.apply_suspect_phantom(&[("2026-12-28".into(), "Quiz · Errori da rivedere".into())]), 0);
    }

    #[test]
    fn dedup_historical_twin_async_order_and_sync_day_bound() {
        let mut d2 = StudyLog::default();
        for (d, s) in [
            ("2026-12-28", 3_863),
            ("2026-12-26", 5_544),
            ("2026-12-24", 6_691),
            ("2026-12-23", 10_380),
            ("2026-12-22", 12_916),
            ("2026-12-14", 10_211),
            ("2026-12-01", 10_151),
            ("2026-11-30", 6_743),
            ("2026-12-30", 4_000),
        ] {
            d2.days.insert(d.into(), s);
        }
        // il 29/12 d1 ha ancora 25600 su 2026-12-28
        let d1_old = DevLog {
            days: [
                ("2026-12-28".into(), 25_600),
                ("2026-12-26".into(), 9_646),
                ("2026-12-24".into(), 6_697),
                ("2026-12-23".into(), 10_369),
                ("2026-12-22".into(), 12_906),
                ("2026-12-14".into(), 8_875),
                ("2026-12-01".into(), 3_540),
                ("2026-11-30".into(), 6_756),
                ("2026-12-30".into(), 4_001),
            ]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        d2.others.insert("0b73".into(), d1_old);
        let day1 = chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
        let cut1 = d2.dedup_historical_twin("0b73", "8a22", day1);
        assert_eq!(cut1, 6_691 + 10_380 + 12_916 + 6_743);
        assert_eq!(d2.days.get("2026-12-28").copied(), Some(3_863));
        assert_eq!(d2.dedup_peers.get("0b73").map(String::as_str), Some("2026-12-29"));

        // il 05/01 d1 ripara 2026-12-28 a 4000 e reinvia DevLog
        let mut d1_new = d2.others["0b73"].clone();
        d1_new.days.insert("2026-12-28".into(), 4_000);
        d2.others.insert("0b73".into(), d1_new);
        let day2 = chrono::NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        let cut2 = d2.dedup_historical_twin("0b73", "8a22", day2);
        assert_eq!(cut2, 3_863);
        assert!(!d2.days.contains_key("2026-12-28"));
        // giorni non duplicati intatti e giorni > sync_day mai toccati
        assert_eq!(d2.days.get("2026-12-26").copied(), Some(5_544));
        assert_eq!(d2.days.get("2026-12-14").copied(), Some(10_211));
        assert_eq!(d2.days.get("2026-12-01").copied(), Some(10_151));
        assert_eq!(d2.days.get("2026-12-30").copied(), Some(4_000));
    }

    #[test]
    fn suspect_phantom_days_apply_and_dismiss() {
        let tz = chrono::FixedOffset::east_opt(0).unwrap();
        let d_cov = tz.with_ymd_and_hms(2026, 11, 23, 10, 0, 0).unwrap().timestamp();
        let mut log = StudyLog::default();
        log.init_repair_cutoff(chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
        // 22/11: 21620 s (sospetto)
        log.days.insert("2026-11-22".into(), 21_620);
        log.pts.insert("2026-11-22".into(), 21_620.0);
        log.what.insert("2026-11-22".into(), [("EGI".into(), 21_620)].into_iter().collect());
        // 21/11: 22500 s (multiplo di 300, oltre +120 s -> non sospetto)
        log.days.insert("2026-11-21".into(), 22_500);
        log.what.insert("2026-11-21".into(), [("EGI".into(), 22_500)].into_iter().collect());
        // 23/11: coperto da `past` -> non sospetto
        log.days.insert("2026-11-23".into(), 21_600);
        log.what.insert("2026-11-23".into(), [("EGI".into(), 21_600)].into_iter().collect());
        log.past.push(SessLedger {
            start: d_cov,
            end: d_cov + 21_600,
            segs: vec![StudySeg {
                start: d_cov,
                end: d_cov + 21_600,
                mult: 1.0,
                what: "EGI".into(),
                bonus: 0.0,
                exam: String::new(),
            }],
        });

        let suspects = log.suspect_phantom_days(&tz);
        assert_eq!(suspects, vec![("2026-11-22".into(), "EGI".into(), 21_620)]);

        // dismiss su una copia lascia il giorno intatto e non lo ripropone
        let mut dismissed = log.clone();
        dismissed.dismiss_suspect_phantom(&["2026-11-22".into()]);
        assert_eq!(dismissed.days.get("2026-11-22").copied(), Some(21_620));
        assert!(dismissed.suspect_phantom_days(&tz).is_empty());

        // apply toglie esattamente 21600 s con punti proporzionali ed è idempotente
        let pairs: Vec<(String, String)> = suspects.into_iter().map(|(d, a, _)| (d, a)).collect();
        assert_eq!(log.apply_suspect_phantom(&pairs), MAX_RUN as u64);
        assert_eq!(log.days.get("2026-11-22").copied(), Some(20));
        assert!((log.pts["2026-11-22"] - 20.0).abs() < 1e-6);
        assert_eq!(log.apply_suspect_phantom(&pairs), 0);
        assert!(log.suspect_phantom_days(&tz).is_empty());
    }

    #[test]
    fn reconcile_cached_others_cleans_on_startup_offline() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();

        // B con A in cache: rimuove 24/12, 23/12, 22/12, 30/11 e lascia 26/12, 14/12
        let mut d2 = StudyLog::default();
        d2.init_repair_cutoff(today);
        for (d, s) in [
            ("2026-12-26", 5_544),
            ("2026-12-24", 6_691),
            ("2026-12-23", 10_380),
            ("2026-12-22", 12_916),
            ("2026-12-14", 10_211),
            ("2026-11-30", 6_743),
        ] {
            d2.days.insert(d.into(), s);
        }
        let d1_cached = DevLog {
            days: [
                ("2026-12-26".into(), 9_646),
                ("2026-12-24".into(), 6_697),
                ("2026-12-23".into(), 10_369),
                ("2026-12-22".into(), 12_906),
                ("2026-12-14".into(), 8_875),
                ("2026-11-30".into(), 6_756),
            ]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        d2.others.insert("disp-a".into(), d1_cached);
        // mai confermato da un collegamento: la cache da sola non toglie giorni
        assert_eq!(d2.reconcile_cached_others("disp-b", today), (0, false));
        d2.dedup_peers.insert("disp-a".into(), today.format("%Y-%m-%d").to_string());
        let (cut2, peers_changed2) = d2.reconcile_cached_others("disp-b", today);
        assert_eq!(cut2, 6_691 + 10_380 + 12_916 + 6_743);
        assert!(!peers_changed2);
        assert_eq!(d2.days.get("2026-12-26").copied(), Some(5_544));
        assert_eq!(d2.days.get("2026-12-14").copied(), Some(10_211));
        assert!(!d2.days.contains_key("2026-12-24"));
        assert!(!d2.days.contains_key("2026-12-23"));
        assert!(!d2.days.contains_key("2026-12-22"));
        assert!(!d2.days.contains_key("2026-11-30"));
        assert_eq!(d2.reconcile_cached_others("disp-b", today), (0, false));

        // A con B in cache: ripara giorno fantasma 25600 -> 4000 s (theirs 3863)
        let mut d1 = StudyLog::default();
        d1.init_repair_cutoff(today);
        d1.days.insert("2026-12-28".into(), 25_600);
        d1.what.insert(
            "2026-12-28".into(),
            [("Quiz · Errori da rivedere".into(), 21_653), ("Diritto pubblico".into(), 2_853)].into_iter().collect(),
        );
        d1.others.insert(
            "disp-b".into(),
            DevLog { days: [("2026-12-28".into(), 3_863)].into_iter().collect(), ..Default::default() },
        );
        let (cut1, peers_changed1) = d1.reconcile_cached_others("disp-a", today);
        assert_eq!(cut1, MAX_RUN as u64);
        assert!(!peers_changed1);
        assert_eq!(d1.days.get("2026-12-28").copied(), Some(4_000));
        assert_eq!(d1.what["2026-12-28"].get("Quiz · Errori da rivedere").copied(), Some(53));
        assert_eq!(d1.reconcile_cached_others("disp-a", today), (0, false));
    }
}

#[cfg(test)]
#[path = "group_edge_focus.rs"]
mod edge_focus;

#[cfg(test)]
#[path = "group_edge_log.rs"]
mod edge_log;

#[cfg(test)]
#[path = "group_sync_sim.rs"]
mod sync_sim;
