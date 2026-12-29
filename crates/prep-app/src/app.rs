//! Controller: collega la UI Slint al nucleo `prep-core`.

use crate::periodic;
use crate::{
    AppState, AppWindow, BlockVM, BookVM, BtDevVM, CarVM, CrewVM, CupShelfVM, CupVM, ExamDateVM, ExamSectionVM, ExamVM,
    FeedbackVM, FlagVM, FocusAppVM, GoalVM, GpBookVM, GroupVM, JoinReqVM, NavCellVM, NavRowVM, NewsVM, OfferVM,
    OptionVM, PeerVM, QzOptVM, RankVM, ResultItemVM, SimRowVM, SimSrcVM, SprintVM, SubjectVM, SwRowVM, SwSubVM,
    SwatchVM, TocVM, ToolVM, TopicVM, UnitVM,
};
use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use prep_core::answer::{is_correct, Given};
use prep_core::content::Content;
use prep_core::feedback::Feedback;
use prep_core::latex;
use prep_core::markdown::{self, Block, Section};
use prep_core::model::{BookRef, QKind, Question};
use prep_core::p2p;
use prep_core::progress::{build_history, compute, exam_pace, Assessment, History, Progress};
use prep_core::select::{self, Scope};
use prep_core::session::{Item, Session, SessionKind};
use prep_core::store::Store;
use prep_core::sync::{self, SyncReport};
use prep_core::vfs;
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
// Instant portabile: nel browser std::time::Instant non esiste
use web_time::Instant;

/// Versione delle note legali: aumentandola l'app le richiede di nuovo.
mod agenda;
mod books;
mod calendar;
mod cards;
mod contents;
mod contest;
mod creator;
mod devices;
mod exams;
mod feedback;
mod festa;
mod filesheet;
mod focus;
mod github;
mod goals;
mod group;
mod locker;
mod mappa;
mod modello;
mod news;
mod nudge;
mod pdftools;
mod pixel;
mod planner;
mod podium;
mod profile;
mod quiz;
mod quiz_setup;
mod relaysync;
mod report;
mod sday;
mod sday_scelta;
mod simlog;
mod simshape;
mod simsrc;
mod simweights;
mod strada;
mod tools;
mod updates;
mod volo;

const LEGAL_VERSION: u32 = 4;
const LEGAL_TEXT: &str = "Tremendous Preparator è un programma libero (licenza GPL-3.0 o successive), fornito «così com'è», \
senza garanzie di alcun tipo. Chi lo ha scritto non risponde di danni o conseguenze derivanti dal suo uso.

• Contenuti. L'app non contiene e non distribuisce libri, quiz, flashcard o altro materiale di studio. Quello che importi \
(pacchetti, libri o slide convertiti, domande generate con l'intelligenza artificiale) è sotto la tua esclusiva \
responsabilità: assicurati di averne il diritto, usalo solo per studio personale e non condividerlo con chi non ne ha \
diritto. Nessuno ne verifica la correttezza: controlla sempre sulle fonti ufficiali.

• Servizi esterni. L'app non ha server e non raccoglie dati. Se attivi la sincronizzazione tra dispositivi, i dati \
viaggiano cifrati, direttamente tra i dispositivi quando la rete lo permette e altrimenti attraverso relay pubblici \
gestiti da terzi, che scegli tu nelle Opzioni; per stabilire il collegamento diretto l'app chiede il proprio indirizzo \
a server STUN pubblici (Google, Cloudflare), che non ricevono dati. I relay di norma inoltrano i messaggi senza \
conservarli; fanno eccezione gli avvisi «vieni a studiare» dei gruppi di studio e l'ultima scheda di ogni dispositivo (tempi, \
punti, stato e profilo), che restano cifrati sui relay per arrivare anche a chi è offline e scadono dopo 48 ore (un relay potrebbe non rispettare la scadenza). Foto profilo \
e del gruppo e il nome utente li vedono i membri dei gruppi in cui entri. Se configuri GitHub, i progressi vanno nel tuo \
repository. Questi servizi hanno le loro condizioni e la loro gestione dei dati (per esempio \
possono vedere l'indirizzo IP): usarli è una tua scelta, e la password della sincronizzazione va custodita da te. \
La prima volta che usi l'OCR l'app scarica i suoi modelli (progetto ocrs di Robert Knight, licenza CC BY-SA 4.0) \
da GitHub o da Amazon S3; le pagine da leggere restano sul dispositivo. Quando scegli la strada dello study day, l'app chiede \
percorso, mappa e immagini del terreno a servizi pubblici (Valhalla di FOSSGIS, OpenFreeMap, EOX, Amazon S3): vedono i due posti scelti e \
l'indirizzo IP, non chi sei. Scegli due posti pubblici, non casa tua.

• Strade dello study day. Dati © OpenStreetMap contributors (ODbL 1.0) con lo schema OpenMapTiles, tessere di OpenFreeMap, \
percorsi di Valhalla (FOSSGIS). Colori del terreno: EOxCloudless 2016 di EOX IT Services GmbH, con dati Copernicus Sentinel modificati \
(CC BY 4.0), e © ESA WorldCover 2021, con dati Copernicus Sentinel modificati elaborati dal consorzio ESA WorldCover (CC BY 4.0). \
Altezze: Terrain Tiles di Mapzen su AWS. Elenco dei posti: GeoNames (CC BY 4.0). I limiti e i cartelli servono solo al gioco: \
possono essere sbagliati, per strada vale la segnaletica vera.

• Risultati. Percentuali di preparazione, punteggi attesi, simulazioni e obiettivi sono stime indicative e non \
garantiscono l'esito di alcun esame.

• Immagini. Il pinguino tra i mezzi della gara è ispirato a Tux, disegnato da Larry Ewing (lewing@isc.tamu.edu) con \
The GIMP.

Toccando «Ho letto e accetto» dichiari di aver letto queste condizioni e di accettarle.";

pub const APP_VERSION: &str = env!("APP_VERSION");

const PRACTICE_N: usize = 20;

fn resolve_practice_n(saved: u32) -> usize {
    if saved == 0 {
        PRACTICE_N
    } else {
        (saved as usize).clamp(1, 200)
    }
}
const REVIEW_N: usize = 20;
const CARDS_MAX: usize = 30;
const CARDS_NEW: usize = 15;
/// giorni senza allenamento dopo cui un argomento va ripassato
const REVIEW_AFTER_DAYS: i64 = 2;

// pagine (vedi ui/state.slint)
const P_HOME: i32 = 0;
const P_STUDY: i32 = 1;
const P_UNIT: i32 = 2;
const P_QUIZ: i32 = 3;
const P_RESULTS: i32 = 4;
const P_CARDS: i32 = 5;
const P_FLAGS: i32 = 6;
const P_SETTINGS: i32 = 7;
const P_DECKS: i32 = 8;
const P_READER: i32 = 9;
const P_FEEDBACK: i32 = 10;
const P_GOALS: i32 = 11;
const P_TOOL: i32 = 12;
const P_GROUP: i32 = 13;
const P_CONTENTS: i32 = 14;
const P_PDFTOOLS: i32 = 15;
const P_CREATOR: i32 = 16;
const P_SIMLOG: i32 = 17;
const P_TU: i32 = 18;
const P_LOCKER: i32 = 19;
const P_CAL: i32 = 20;

/// Pagina principale di ciascuna destinazione della barra (Traguardo: Oggi, Studia, Squadra, Tu).
fn tab_page(tab: i32) -> i32 {
    match tab {
        1 => P_STUDY,
        2 => P_GROUP,
        3 => P_TU,
        _ => P_HOME,
    }
}

fn mmss(secs: f64) -> String {
    let s = secs.max(0.0).round() as u32;
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Un tempo in minuti come si scrive nelle frasi: «45 min», «2 h», «6 h 05 min».
fn tempo(m: u32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02} min"),
    }
}

fn hm(s: u64) -> String {
    if s == 0 {
        String::new()
    } else if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", (s + 30) / 60)
    } else {
        format!("{} h {:02} min", s / 3600, (s % 3600) / 60)
    }
}

fn it1(x: f64) -> String {
    format!("{:.1}", x).replace('.', ",")
}

/// testo con eventuale LaTeX in linea convertito in Unicode
fn tx(s: &str) -> SharedString {
    SharedString::from(latex::render_inline(s).as_str())
}

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

type PitKey = (usize, usize, Vec<i64>);

/// Collegamenti diretti (WebRTC) al massimo per il gruppo di studio: oltre, i relay.
const GROUP_DIRECT: usize = 8;

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Aggiorna sul posto un elenco già mostrato: cambia solo le righe diverse, così l'interfaccia
/// non ricrea ogni volta tutti gli elementi (la Squadra si aggiorna ogni secondo). Se l'elenco
/// attuale non è un `VecModel` ne restituisce uno nuovo da impostare.
fn sync_model<T: Clone + PartialEq + 'static>(cur: ModelRc<T>, v: Vec<T>) -> Option<ModelRc<T>> {
    let Some(m) = cur.as_any().downcast_ref::<VecModel<T>>() else {
        return Some(model(v));
    };
    let n = v.len();
    for (i, x) in v.into_iter().enumerate() {
        if i < m.row_count() {
            if m.row_data(i).as_ref() != Some(&x) {
                m.set_row_data(i, x);
            }
        } else {
            m.push(x);
        }
    }
    while m.row_count() > n {
        m.remove(m.row_count() - 1);
    }
    None
}

struct Quiz {
    kind: SessionKind,
    subject: Option<String>,
    unit: Option<String>,
    title: String,
    questions: Vec<Question>,
    /// ordine in cui sono mostrate le opzioni: perm[i][posizione] = indice originale
    perm: Vec<Vec<usize>>,
    given: Vec<Given>,
    unsure: Vec<bool>,
    checked: Vec<bool>,
    secs: Vec<f64>,
    idx: usize,
    /// la domanda più avanti a cui si è arrivati (si può tornare indietro)
    far: usize,
    started: DateTime<Utc>,
    shown_at: Instant,
    deadline: Option<Instant>,
    /// simulazioni: peso delle unità usato per materia (finisce nel registro)
    weights: BTreeMap<String, prep_core::simweights::Weights>,
    /// secondi dopo la conferma, a leggere la correzione (`secs` = solo fino alla risposta)
    read_secs: Vec<f64>,
    /// allenamento e ripasso: ritmo delle risposte e banner «Stai andando veloce»
    pace: prep_core::pace::Pace,
    /// banner e domanda fino alla quale resta (quella dopo l'avviso compresa)
    banner: Option<(String, usize)>,
    /// domanda messa al posto di un'altra perché più semplice, dopo tre errori di fila
    easier: Option<usize>,
    /// dopo un errore: fine dell'attesa per leggere la spiegazione («Avanti» prima la salta)
    next_at: Option<Instant>,
    /// durata intera di quell'attesa (secondi), per l'anellino
    next_len: f64,
    /// passati oltre durante l'attesa (nel registro solo se poi non la si legge tornando indietro)
    hurried: Vec<bool>,
    /// simulazioni: minuti dati per tutta la prova (0 = senza limite)
    minutes: Option<u32>,
    /// «Non lo so»: lacuna dichiarata, nessuna risposta data
    dontknow: Vec<bool>,
    /// dopo un errore: perché (uno di `prep_core::session::WHY`), facoltativo
    why: Vec<Option<String>>,
    /// simulazione con la correzione a ogni domanda, come nei quiz (resta una simulazione:
    /// tempo, punteggio, registro)
    instant: bool,
    /// avviso di refuso in corso: (risposta scritta, risposta giusta vicina); si conferma solo
    /// riscrivendola
    typo_warn: Vec<Option<(String, String)>>,
    /// riscritta giusta dopo l'avviso di refuso: conta come giusta, segnata nel registro
    typo: Vec<bool>,
    /// «Aggiungi ai termini» premuto dopo la risposta
    term: Vec<bool>,
    /// «Era giusta» sulla domanda aperta: (id, risposta), si salva andando avanti e fino ad
    /// allora si annulla
    contest: Option<(String, String)>,
}

/// «Prima la teoria»: sotto questa padronanza un argomento senza domande oggi parte dalla lettura…
const THEORY_BELOW: f64 = 0.2;
/// …finché oggi non lo si è letto per almeno questi secondi («teoria ✓»).
const THEORY_SECS: u32 = 120;

/// Lettore dei libri fermo (stessa sezione, stesso punto) da più di così: non si conta.
const READ_IDLE: Duration = Duration::from_secs(180);

/// Lettura della correzione contata per domanda, al massimo (secondi).
const READ_CAP: f64 = 300.0;

impl Quiz {
    /// Correzione alla consegna (simulazione come all'esame): niente risposta giusta prima della fine.
    fn is_exam(&self) -> bool {
        self.kind == SessionKind::Exam && !self.instant
    }
    /// Simulazione (anche con la correzione a ogni domanda): registra tutte le domande e si
    /// valuta con le regole d'esame.
    fn is_sim(&self) -> bool {
        self.kind == SessionKind::Exam
    }
    fn account_time(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.shown_at).as_secs_f64();
        self.add_time(self.idx, dt);
        self.shown_at = now;
    }
    /// Il tempo dopo la conferma (correzione aperta) è lettura, al massimo [`READ_CAP`] secondi
    /// per domanda; prima della conferma, o in simulazione d'esame, è tempo di risposta.
    fn add_time(&mut self, i: usize, dt: f64) {
        if self.checked[i] && !self.is_exam() {
            self.read_secs[i] = (self.read_secs[i] + dt).min(READ_CAP);
        } else {
            self.secs[i] += dt;
        }
    }
    /// Si lascia la domanda (avanti, indietro, fine): conta il tempo e, se l'attesa dopo un errore
    /// non era finita, segna la spiegazione come saltata.
    fn leave(&mut self) {
        self.account_time();
        let now = Instant::now();
        if self.next_at.take().is_some_and(|t| t > now) {
            self.hurried[self.idx] = true;
        }
    }
    /// Spiegazione saltata davvero: passati oltre prima del tempo e mai letta abbastanza dopo.
    fn skipped_read(&self, i: usize) -> bool {
        let need = prep_core::pace::wait_after_wrong(self.questions[i].explanation.chars().count());
        self.hurried[i] && self.read_secs[i] < need
    }
}

/// Quiz/simulazione in corso salvato su disco: permette pausa e ripresa (anche dopo
/// la chiusura dell'app). Resta solo sul dispositivo, non viene committato.
#[derive(Serialize, Deserialize)]
struct SavedQuiz {
    kind: SessionKind,
    subject: Option<String>,
    unit: Option<String>,
    title: String,
    ids: Vec<String>,
    given: Vec<Option<String>>,
    unsure: Vec<bool>,
    checked: Vec<bool>,
    secs: Vec<f64>,
    idx: usize,
    started: DateTime<Utc>,
    remaining_secs: Option<u64>,
    saved_at: DateTime<Utc>,
    #[serde(default)]
    perm: Vec<Vec<usize>>,
    /// salvataggi di prima di `read_secs`: tempo fino alla conferma (in `secs` anche la lettura)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ans_secs: Vec<f64>,
    #[serde(default)]
    read_secs: Vec<f64>,
    #[serde(default)]
    dontknow: Vec<bool>,
    #[serde(default)]
    why: Vec<Option<String>>,
    #[serde(default)]
    typo: Vec<bool>,
    #[serde(default)]
    term: Vec<bool>,
    #[serde(default)]
    hurried: Vec<bool>,
    #[serde(default)]
    minutes: Option<u32>,
    #[serde(default)]
    instant: bool,
    #[serde(default)]
    far: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    weights: BTreeMap<String, prep_core::simweights::Weights>,
}

fn encode_given(g: &Given) -> Option<String> {
    match g {
        Given::None => None,
        Given::Option(i) => Some(format!("o:{i}")),
        Given::Text(t) => Some(format!("t:{t}")),
    }
}

fn decode_given(s: &Option<String>) -> Given {
    match s.as_deref() {
        Some(x) if x.starts_with("o:") => x[2..].parse().map(Given::Option).unwrap_or(Given::None),
        Some(x) if x.starts_with("t:") => Given::Text(x[2..].to_string()),
        _ => Given::None,
    }
}

struct CardRun {
    subject: Option<String>,
    /// mazzo «Termini da fissare»: carte fatte dalle domande; `deadline` per i 5 minuti
    terms: bool,
    deadline: Option<Instant>,
    queue: Vec<String>,
    requeued: BTreeMap<String, u8>,
    idx: usize,
    flipped: bool,
    unsure: bool,
    items: Vec<Item>,
    started: DateTime<Utc>,
    shown_at: Instant,
    saved: bool,
}

struct ReaderEntry {
    chapter: String,
    /// argomenti del syllabus della sezione (o del capitolo): «Quiz su …» nel lettore
    topics: Vec<String>,
    blocks: Rc<Vec<Block>>,
    /// Grassetto e corsivo dei blocchi che ne hanno (indice del blocco, markdown ridotto).
    rich: Rc<Vec<(usize, String)>>,
    section: Section,
    file: String,
}

struct Reader {
    title: String,
    entries: Vec<ReaderEntry>,
    pos: usize,
    return_page: i32,
}

#[derive(Clone)]
enum Dialog {
    QuitQuiz,
    SubmitExam,
    /// ✕ sul quiz in pausa
    DropPaused,
    /// un altro quiz con uno già in pausa: quello nuovo (ok) o riprendere (alt)
    ReplacePaused(Box<quiz::NextQuiz>),
    RemoveExam(String),
    /// esame dell'agenda (senza pacchetto)
    RemoveSubject(String),
    LeaveGroup(String),
    /// recupera oggi lo study day saltato
    SdayRecover,
    Kick(String),
    /// rapporto di un errore della sessione precedente, da segnalare
    Crash,
    /// togliere un file dai contenuti dell'esame
    RemoveContent(String),
    /// più file dei contenuti scelti insieme
    RemoveContents(Vec<String>),
    /// avviare la concentrazione (blocca il telefono): riepilogo, poi le conseguenze
    FocusStart,
    FocusStart2,
    /// interrompere a forza il blocco di concentrazione (con il malus)
    FocusBreak,
    /// concentrazione finita qui, sessione ancora aperta sull'altro proprio dispositivo: terminarla
    TwinStop(String, i64),
    /// «Hai studiato tutto il tempo?»: la sessione iniziata allora
    Worked(i64),
    /// solo un avviso (un tasto)
    Notice,
    /// giorni sospetti con possibili 6 h fantasma da rimuovere o tenere
    RepairSuspect(Vec<(String, String)>),
    /// invito ricevuto da link/intent: chiede conferma esplicita prima di entrare nel gruppo
    JoinInvite(String),
    /// file/pacchetto consegnato da un'altra app (o fallback Download): chiede conferma prima di importare
    ImportIntent(PathBuf),
    /// ripartenza dopo una pausa: «Ricalibra» (ok) o «Sposta e basta» (alt)
    Restart,
    /// completamento contestato: «la mia risposta era giusta» (sessione già salvata, se c'è)
    Contest {
        id: String,
        given: String,
        session: Option<String>,
    },
}

pub struct Ctrl {
    ui: slint::Weak<AppWindow>,
    store: Store,
    content: Content,
    sessions: Vec<Session>,
    history: History,
    assessment: Option<Assessment>,
    progress: Progress,
    from_repo: bool,
    unit_id: String,
    quiz: Option<Quiz>,
    cards: Option<CardRun>,
    results: Option<Session>,
    pending_flags: BTreeMap<String, bool>,
    dialog: Option<Dialog>,
    reader: Option<Reader>,
    /// foglio «Come vuoi studiarlo?» degli obiettivi: i rimandi dei libri mostrati
    gp_refs: Vec<BookRef>,
    fb_item: Option<String>,
    last_save: Instant,
    syncing: bool,
    /// inizio della sincronizzazione in corso (gli obiettivi del mattino la aspettano un poco)
    sync_since: Option<Instant>,
    sync_verbose: bool,
    /// proposta di obiettivi del giorno (se non ancora confermati) e selezione dell'utente
    plan: Option<prep_core::plan::DayPlan>,
    plan_sel: Vec<bool>,
    /// argomenti aggiunti a mano alla proposta (prima della conferma)
    plan_extra: Vec<String>,
    /// piano giorno per giorno (Obiettivi · Settimana e Mese): applicato e proposta in attesa,
    /// variante della proposta, settimana e mese mostrati, giorno aperto, modifiche da salvare,
    /// e le scelte del foglio «Il tuo tempo» non ancora ricalcolate
    sched: Option<prep_core::schedule::Schedule>,
    sched_prop: Option<prep_core::schedule::Schedule>,
    sched_variant: u32,
    sched_week_off: i32,
    /// calendario di tutti gli esami
    cal: calendar::Cal,
    /// appelli scritti nel pacchetto aperto (quelli in uso vengono dall'agenda)
    pack_dates: Vec<(String, String)>,
    sched_day: Option<NaiveDate>,
    sched_dirty: bool,
    plan_minutes: Option<[u32; 7]>,
    plan_sim: Option<u32>,
    plan_auto: Option<bool>,
    /// giorno in cui il piano ha già dato gli obiettivi di oggi (una volta al giorno)
    plan_synced: Option<NaiveDate>,
    /// la pagina Feedback è stata aperta dalle Opzioni (il tasto indietro ci ritorna)
    feedback_from_settings: bool,
    /// tavola periodica inclusa (strumento costruito alla prima apertura)
    periodic: Option<prep_core::tools::Tool>,
    /// strumento aperto e valori dei campi del calcolatore
    tool: Option<prep_core::tools::Tool>,
    tl_values: Vec<f64>,
    /// strumento ricevuto come file, in attesa di scegliere il pacchetto
    ct_pending: Option<Vec<u8>>,
    /// ordine delle opzioni del quiz appena finito, per mostrare i risultati con le stesse lettere
    result_perm: std::collections::HashMap<String, Vec<usize>>,
    tick: Timer,
    toast_timer: Timer,
    /// controlla la cartella import/ (file passati da Android con «Apri con» o dal selettore)
    import_timer: Timer,
    importing: bool,
    flag_timer: Timer,
    qz: QuizSetup,
    /// esami installati e quello attivo
    exams: prep_core::exams::Registry,
    /// esame da eliminare in attesa del secondo tocco di conferma
    /// sincronizzazione tra i propri dispositivi in corso
    p2p: Option<P2p>,
    /// condivisione di un esame con un'altra persona in corso
    share: Option<P2p>,
    /// gruppo di studio attivo collegato
    group: Option<P2p>,
    groups: prep_core::group::Groups,
    study_log: prep_core::group::StudyLog,
    /// esami (anche senza pacchetto), appelli e ore libere
    agenda: prep_core::agenda::Agenda,
    /// materia scelta per il cronometro (voce dell'agenda)
    ag_subject: String,
    /// esame aperto nel foglio
    ag_draft: Option<agenda::Draft>,
    /// esame dell'attività in `last_doing`
    last_exam: String,
    study_state: prep_core::group::State,
    /// sessione partita da sola (quiz, flashcard, libro): solo punti, agli altri si è al paddock
    study_auto: bool,
    auto: prep_core::autorun::AutoRun,
    /// inizio (secondi Unix) del tratto di studio in corso, non ancora nel registro
    study_since: Option<i64>,
    /// moltiplicatore (con e senza concentrazione) del tratto in corso: quando cambia il tratto
    /// si chiude, così i secondi già fatti restano al valore di prima
    study_seg: Option<(f64, f64)>,
    /// inizio del pit stop in corso
    pit_since: Option<i64>,
    /// ultima attività di studio riconosciuta (per «cosa sta studiando»)
    last_doing: String,
    /// circuito mostrato (indice), per non ricalcolarlo a ogni secondo
    circuit_shown: Option<usize>,
    /// vista della gara scelta a mano (true = tutto il circuito), valida finché non cambia lo stato
    race_view: Option<(prep_core::group::State, bool)>,
    /// monoposto in pista: modello aggiornato riga per riga (sostituirlo ricreerebbe gli
    /// elementi e farebbe ripartire le animazioni)
    cars_model: Rc<VecModel<CarVM>>,
    /// il circuito dall'alto a pixel (vista d'insieme)
    map: mappa::MapState,
    /// mappa a tappe: unità → tappa consigliata e stelle viste l'ultima volta (in questa sessione)
    map_seen: std::collections::HashMap<String, (i32, Vec<i32>)>,
    /// mezzo già disegnato per la mappa a tappe (modello, colore, abiti)
    map_look: Option<(String, u32, String)>,
    /// squadra dei box di ogni sosta in corso: (membro, inizio sosta) → meccanici
    crews: BTreeMap<(String, i64), ModelRc<CrewVM>>,
    /// pagina da cui è partito il quiz (o il mazzo di flashcard) in corso: ci si torna alla fine
    session_return: Option<i32>,
    /// foglio «Fonti della simulazione»: bozza e materia (vuota = tutte)
    sim_src_draft: Option<simsrc::SimSrcDraft>,
    /// foglio «Domande e tempo»: materia scelta ("" = tutte) e bozza
    /// bozza del foglio: materie, domande e minuti, senza limite di tempo
    sim_shape: Option<(String, prep_core::simshape::Shape, bool)>,
    /// foglio dei file aperto (esporta, backup, ripristino) e generazione del calcolo della dimensione
    fsheet: Option<filesheet::FileSheet>,
    fs_gen: u64,
    sim_src_sid: String,
    /// stato della sessione dell'altro proprio dispositivo già mandato al blocco nativo (-1 = nessuno)
    focus_twin_session: i32,
    /// blocco fatto ripartire dopo un aggiornamento dell'app: quando (vedi `focus_watch`)
    focus_resumed: Option<i64>,
    /// lettura dei libri non ancora scritta su disco (`letture.json`)
    reading_pending: prep_core::reading::ReadingLog,
    /// ultimo campione del tempo di lettura, posizione nel libro (sezione, scorrimento) e
    /// ultima volta che è cambiata: senza movimenti per [`READ_IDLE`] non si conta
    read_last: Option<Instant>,
    read_key: Option<(usize, i32)>,
    read_active: Instant,
    read_frac: f64,
    /// app in secondo piano (Android): il lettore non conta finché non si torna
    read_hidden: bool,
    /// da quando la concentrazione accodata sembra senza sessione (vedi `focus_clear_orphan`)
    focus_orphan_since: i64,
    /// monoposto in gara: posizione e velocità mandate all'interfaccia e quando (secondi Unix
    /// con i millesimi), per correggere a poco a poco invece che a scatti
    car_track: std::collections::HashMap<String, (f64, f64, f64)>,
    /// quando sono state calcolate le posizioni delle monoposto mandate all'interfaccia
    cars_at: Option<Instant>,
    /// posti dei pit stop già calcolati: (circuito, membri, soste) → (lato, fila)
    pit_cache: Option<(PitKey, Vec<(f64, u32)>)>,
    /// foto già decodificate per l'interfaccia (hash → immagine)
    photos: BTreeMap<String, slint::Image>,
    /// immagine in ritaglio: (profilo «user» o «group», immagine)
    crop: Option<(String, image::DynamicImage)>,
    /// foto chieste agli altri / mandate da poco (hash → istante), per non ripetere
    photo_asked: BTreeMap<String, i64>,
    photo_sent: BTreeMap<String, i64>,
    /// avvisi mandati da poco (destinatario → istante)
    ping_sent: BTreeMap<String, i64>,
    /// rimozione di un membro in attesa di conferma
    /// ultimo invio delle impostazioni del gruppo (amministratore)
    info_sent: i64,
    /// ultima richiesta di entrare (o della chiave) mandata al gruppo attivo
    join_req_sent: i64,
    /// id utente già calcolato (e quando)
    uid_cache: Option<(String, i64)>,
    /// app installate (per la concentrazione): pacchetto, nome, icona
    focus_apps: Vec<(String, String, Option<slint::Image>)>,
    /// computer: la pillola flottante della concentrazione (finestra sempre in primo piano)
    #[cfg(target_os = "linux")]
    focus_pill: Option<crate::FocusPill>,
    /// elenco delle app in caricamento (in background)
    focus_loading: bool,
    /// avvio della concentrazione in attesa di conferma
    focus_confirm: Option<Instant>,
    /// chi ha annunciato ciascuna foto (hash → dispositivo): a lui si chiede
    photo_src: BTreeMap<String, String>,
    group_period: prep_core::group::Period,
    group_timer: Timer,
    group_last_send: i64,
    /// ultimo «aspetto in gara» mandato (stato, moltiplicatore, effetti, ritmo, sosta): quando
    /// cambia lo stato parte subito, senza aspettare il giro dei 10 s
    race_sig: String,
    /// moltiplicatore (×100) dell'ultimo stato mandato per un cambio in gara
    race_mult: i32,
    /// stati e schede degli altri arrivati ma non ancora salvati (si salva al più ogni 30 s: con
    /// gli invii immediati sarebbero molte scritture al secondo)
    groups_dirty: bool,
    groups_saved: i64,
    /// ultima volta che si è mandata la mappa di calore al gruppo
    hist_sent: i64,
    /// schede degli altri ripetute al gruppo; propria scheda lasciata sui relay (quando e con
    /// quale stato)
    cards_sent: i64,
    card_stored: (i64, prep_core::group::State),
    /// schede di tutti da ripetere a chi è appena tornato, se nessun altro lo fa prima (istante)
    cards_due: i64,
    /// schede di tutto il gruppo lasciate sui relay da ultimo collegato: (quando, firma)
    snap: (i64, String),
    /// scheda dei propri dispositivi lasciata sui relay: (quando, firma)
    own_card: (i64, String),
    /// schede conservate dei propri altri dispositivi: id → (nome, quando è stata scritta)
    own_cards: BTreeMap<String, (String, i64)>,
    /// ultima «Sincronizza ora» (e fino a quando l'icona gira)
    sync_now_at: i64,
    /// pacchetto che arriva come file: (sessione, esame, da chi)
    via_file: Option<(Sess, String, String)>,
    /// chi ha chiesto il pacchetto che si sta esportando (riquadro in alto nel foglio)
    export_ask: String,
    /// calendario del gruppo: per mese (o settimana), quanti mesi/settimane indietro, giorno
    /// toccato (giorni fa)
    gcal_month: bool,
    gcal_off: i32,
    gcal_sel: Option<i64>,
    /// podio della squadra all'avvio: cosa resta da mostrare
    podium_queue: std::collections::VecDeque<(prep_core::podium::Kind, podium::PodShow)>,
    /// quello che si sta mostrando (visto quando lo si chiude)
    podium_cur: Option<prep_core::podium::Kind>,
    /// in attesa dei numeri degli altri fino a quest'istante (0 = niente in attesa)
    podium_wait: i64,
    /// note legali e novità già passate in questa apertura (vengono dopo le premiazioni)
    intro_done: bool,
    /// premiazione a pixel in corso e il suo orologio dei quadri
    festa: Option<festa::Run>,
    festa_timer: Timer,
    /// vista a pixel della gara in Squadra: motore, orologio, misura del riquadro, ultimo segnale
    px: Option<pixel::Px>,
    px_timer: Timer,
    px_size: (f32, f32, f32),
    /// study day: scelte, programma, strada
    sday: sday::Giorno,
    px_seen: Option<Instant>,
    /// intro «scendi in pista» chiesta a mano (dimostrazione)
    px_intro_req: bool,
    /// quando si è premuto «Scendi in pista»: l'intro parte anche se la vista nasce adesso
    px_go: Option<Instant>,
    /// il proprio mezzo di ieri a quest'ora: giri, giri al secondo, di quando è il dato
    ghost: Option<(f64, f64, Instant)>,
    /// anteprime delle skin (colore e abiti con cui sono disegnate)
    skin_previews: Option<((u32, u64), Vec<slint::Image>)>,
    /// miniature dei mezzi dei membri (classifica), per skin, colore e abiti
    skin_thumbs: std::collections::HashMap<(String, u32, u64), slint::Image>,
    /// armadietto aperto: il mezzo girabile e i suoi quadri già pronti
    locker: Option<locker::Locker>,
    /// pagina da cui si è aperto l'armadietto (Tu, Opzioni o Squadra)
    locker_return: i32,
    /// modalità dimostrativa: vetrina degli effetti sulle monoposto
    fx_demo: bool,
    /// passo della vetrina degli effetti (il secondo accende record, paracadute e altro)
    fx_stage: u8,
    /// ricerca tra le app da permettere nella concentrazione
    focus_query: String,
    /// telecamera della gara su un altro membro («Mostra nel circuito»)
    cam_follow: Option<String>,
    // armadietto cambiato qui: quando, finché non lo si è detto agli altri propri dispositivi
    locker_tell: i64,
    // un altro inquadrato adesso, scelto a mano o a caso (`None`: la propria macchina)
    cam_other: Option<String>,
    // la propria macchina era in pista all'ultimo aggiornamento
    cam_me_on: bool,
    // la gara da vicino si era chiusa male: si parte dal circuito finché non si tocca «Segui»
    px_fallback: bool,
    /// profilo aperto (id utente)
    profile_sel: Option<String>,
    /// il suo palco: pilota e mezzo in posa
    posa: Option<profile::Posa>,
    /// strumento PDF in attesa del file scelto
    pdf_pick: Option<pdftools::PdfTool>,
    pdf_return: i32,
    /// pagina di Studia aperta (quiz, flashcard) a cui tornare dopo una sessione
    studia_sub: Option<i32>,
    /// sezione delle Opzioni aperta da «Tu» o «Home»: `(tab_di_ritorno, sec_di_ingresso)`
    setting_back: Option<(i32, i32)>,
    /// OCR in corso: alzato da «Ferma»
    ocr_stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// mappe di calore: mesi indietro (la propria, del membro toccato, del profilo aperto)
    heat_back: [i32; 3],
    /// calendario scelto: "" = il proprio, "*" = del gruppo, altrimenti l'id di un membro
    cal_sel: String,
    /// membro di cui si mostra la mappa (cambiandolo si torna al mese corrente)
    heat_member: String,
    /// inizio della sessione di studio in corso (0 = nessuna)
    session_start: i64,
    /// ultimo stato ricevuto da un altro proprio dispositivo: (dispositivo, stato, inizio
    /// della sua sessione grezzo nel suo orologio, quando è arrivato)
    twin: Option<(String, prep_core::group::State, i64, i64)>,
    /// «Termina» chiesto all'altro proprio dispositivo: (dispositivo, inizio grezzo della sua sessione)
    twin_stop: Option<(String, i64)>,
    /// sessione di un altro proprio dispositivo a cui questa concentrazione si è unita:
    /// (dispositivo, inizio grezzo della sua sessione), persistito per poter «Termina» anche offline
    joined_twin: Option<(String, i64)>,
    /// diagnostica del gruppo attivo: messaggi arrivati, accettati e scartati (ultima ora)
    gdiag: prep_core::group_diag::Diag,
    /// il messaggio del gruppo che si sta trattando arriva dal vivo (non conservato dai relay)
    group_live: bool,
    /// l'evento su `Sess::Sync` in elaborazione è live (dopo `EOSE` del relay, o da WebRTC/BT)
    sync_live: bool,
    /// fino a quest'istante (s) i messaggi in arrivo non sono considerati live per `OwnSkew`
    skew_hold_until: i64,
    /// forza il reinvio immediato della scheda dopo una riparazione automatica all'avvio
    force_card_push: bool,
    /// ultimo avviso per sync P2P scollegato con un altro proprio dispositivo nel gruppo
    sync_warned_at: i64,
    /// istante di avvio dell'app (s)
    started_at: i64,
    /// controllati una volta all'avvio i giorni sospetti da possibili 6 h fantasma
    suspect_prompted: bool,
    /// controllata una volta all'avvio la cache del gruppo per l'avviso sync P2P scollegato
    sync_cache_checked: bool,
    /// ultimo stato di ciascun altro proprio dispositivo (già convertito al nostro orologio)
    /// e quando è arrivato: il suo studio si conta in diretta anche senza essere nello stesso gruppo
    own_devs: BTreeMap<String, (prep_core::group::Status, i64)>,
    /// stima dello scarto orologio (nostro − suo) per ciascun altro proprio dispositivo su `Sess::Sync`
    own_skew: BTreeMap<String, prep_core::group::OwnSkew>,
    /// tratti arrivati da una `OwnCard` conservata senza ancora uno skew live fresco:
    /// (tratti grezzi, istante entro cui applicarli anche senza skew)
    pending_overlap: BTreeMap<String, (Vec<(i64, i64)>, i64)>,
    /// gruppi già annunciati agli altri propri dispositivi (per riannunciarli se cambiano)
    groups_sig: String,
    /// risultati aperti dal registro delle simulazioni (si torna lì)
    results_from_log: bool,
    /// riepilogo dell'allenamento appena finito: risposte date di fretta (vedi `pace`)
    rush_line: Option<String>,
    skip_line: Option<String>,
    /// punti del quiz appena finito: («240 punti · 4 giri», «4 min × 1,0», con il mezzo)
    quiz_pts: Option<(String, String, bool)>,
    evening: Option<nudge::Evening>,
    /// ultima volta che si è toccata l'app, e se in questa sessione è rimasta ferma a lungo
    touch: (i64, bool),
    /// titolo dei risultati mostrati (per ricalcolarli dopo una contestazione)
    results_title: String,
    /// completamenti contestati e non respinti
    accepted: prep_core::contest::Accepted,
    /// contestati e respinti al controllo
    rejected: prep_core::contest::Accepted,
    /// tratto di studio in corso e suoi effetti (punteggio, vedi prep_core::score)
    run: prep_core::score::Run,
    /// concentrazione attiva (scia blu) e altri membri in pista (scia di gruppo)
    focus_on: bool,
    /// «Unisciti alla concentrazione»: fine da usare (ms) al prossimo avvio, e se la propria
    /// segue quella dell'altro dispositivo (allungata là, allungata qui)
    focus_join_until: Option<i64>,
    racing_others: usize,
    /// parte degli obiettivi di oggi fatti, 0..1 (piano: fino a +0,5 al ritmo e coriandoli)
    plan_frac: f64,
    /// record personale: medaglia fino a (ms) e giorno in cui è già stata mostrata
    pb_until: i64,
    pb_day: Option<NaiveDate>,
    /// sorpasso: «+1»/«−1» fino a (ms), segno, posizione precedente tra chi corre
    pass_until: i64,
    pass_sign: i32,
    last_rank: Option<usize>,
    /// ultima notifica della sessione: (istante, stato)
    study_notified: (i64, i32),
    /// skin, colore e abiti del mezzo già disegnato per le notifiche (vedi `notify_car`)
    notify_car: String,
    /// riga della gara per la notifica della concentrazione («Circuito … · giro N · 2° in squadra»)
    notify_race: String,
    /// APK della versione più nuova trovata (vedi `updates`)
    update_url: String,
    /// rami del repository GitHub (vedi `github::gh_load_branches`)
    gh_branches: Vec<String>,
    /// minuti della prossima simulazione (Some(0) = senza tempo), al posto di quelli del pacchetto
    exam_minutes: Option<u64>,
    /// pesi delle unità per la prossima simulazione (li prende `start_quiz`)
    next_weights: BTreeMap<String, prep_core::simweights::Weights>,
    /// foglio «Peso delle unità»: materia mostrata e bozze di tutte le materie
    sim_w: Option<(String, BTreeMap<String, prep_core::simweights::Weights>)>,
    /// scheda aperta nel foglio dei pesi: 0 crocette, 1 completamenti
    sim_w_kind: usize,
    /// «Gestisci contenuti»: filtro (0 tutti, 1 domande, 2 flashcard, 3 libri, 4 altro) e file scelti
    ct_filter: i32,
    /// ricerca tra gli argomenti da aggiungere agli obiettivi
    goal_query: String,
    /// quante righe dell'elenco dei file si mostrano («Mostra altri» le aumenta)
    ct_limit: usize,
    ct_sel: std::collections::BTreeSet<String>,
    update_version: String,
    update_asset: String,
    update_sha256: Option<String>,
    update_sums_url: String,
    update_manifest_url: String,
    update_manifest_sig_url: String,
    /// giri completati finora oggi (per festeggiare il giro nuovo)
    my_laps: u64,
    /// collegamento Bluetooth con un telefono vicino (Android)
    bt: BtState,
    /// accento del tema in uso (primario del tema chiaro)
    accent: Option<u32>,
    /// tonalità di sistema (Material You), se il dispositivo le ha
    system_tones: Option<Vec<u32>>,
}

#[derive(Default)]
struct BtState {
    /// nome del telefono collegato
    connected: Option<String>,
    /// dispositivi trovati: (nome, indirizzo)
    found: Vec<(String, String)>,
    status: String,
}

/// Le due sessioni di rete: i propri dispositivi, o un'altra persona.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sess {
    Sync,
    Share,
    Group,
}

impl Sess {
    fn from_index(i: usize) -> Sess {
        match i {
            0 => Sess::Sync,
            1 => Sess::Share,
            _ => Sess::Group,
        }
    }
}

/// I collegamenti di una sessione hanno indici `sessione * 16 + relay`.
const LINKS_PER_SESS: usize = 16;

/// Stanza di sincronizzazione aperta: motore, collegamenti ai relay e coda d'invio.
struct P2p {
    gen: u64,
    room: p2p::Room,
    signer: p2p::Signer,
    /// firma fissa delle schede conservate (sostituiscono le precedenti anche dopo un riavvio)
    card: p2p::Signer,
    /// per relay: fino a quando non gli si manda niente (ci ha chiesto di rallentare), quante
    /// volte di fila e l'ultima
    pause: Vec<i64>,
    strikes: Vec<u32>,
    /// ultimo evento arrivato da un relay (secondi)
    rx_at: i64,
    /// tolto temporaneamente mentre lavora (ha bisogno del controller come `Host`)
    engine: Option<p2p::Engine>,
    links: Vec<crate::net::Link>,
    relays: Vec<String>,
    open: Vec<bool>,
    subscribed: Vec<bool>,
    /// `true` dopo `["EOSE", ...]` per quel relay: prima sono eventi in cache, non live
    eose: Vec<bool>,
    /// scarto `relay_utc - local_utc` (s) letto dall'header HTTP `Date` all'apertura del WebSocket
    relay_offset: Vec<i64>,
    started: bool,
    queue: std::collections::VecDeque<(String, i64, bool)>,
    timer: Timer,
    ticks: u32,
    /// ultimo giro della pompa (secondi): un salto vuol dire app ferma in sottofondo
    pumped: i64,
    /// progressi ricevuti per l'esame attivo, da ricaricare
    dirty: bool,
    received: usize,
    notice: String,
    /// condivisione: codice da comunicare (vuoto per la sincronizzazione)
    code: String,
    /// condivisione: nome dell'esame mandato (vuoto se si riceve)
    sending: String,
    /// collegamenti diretti (WebRTC) con i dispositivi della stanza
    direct: BTreeMap<String, Direct>,
    /// dispositivi con cui il collegamento diretto non è riuscito (si riprova al prossimo ingresso)
    failed: BTreeSet<String>,
    /// numeratore dei messaggi arrivati per via diretta (id per scartare i doppioni)
    rtc_seq: u64,
}

/// Collegamento diretto con un dispositivo: aperto o in apertura, con i messaggi in attesa.
struct Direct {
    conn: crate::direct::Conn,
    open: bool,
    pending: std::collections::VecDeque<Vec<u8>>,
}

/// Filtri del quiz personalizzato (scheda Quiz).
struct QuizSetup {
    subjects: BTreeSet<String>,
    /// unità spuntate; una materia senza unità spuntate vale per intero
    units: BTreeSet<String>,
    /// fonti escluse (di partenza tutte incluse)
    off_sources: BTreeSet<String>,
    no_mcq: bool,
    no_fill: bool,
    n: usize,
    init: bool,
    /// materie aperte nell'elenco delle unità
    open: BTreeSet<String>,
}

impl Default for QuizSetup {
    fn default() -> Self {
        QuizSetup {
            subjects: BTreeSet::new(),
            units: BTreeSet::new(),
            off_sources: BTreeSet::new(),
            no_mcq: false,
            no_fill: false,
            n: 20,
            init: false,
            open: BTreeSet::new(),
        }
    }
}

impl QuizSetup {
    /// filtri di partenza, con le fonti spente salvate
    fn with_sources(set: &prep_core::store::Settings) -> Self {
        QuizSetup {
            off_sources: set.quiz_off_sources.iter().cloned().collect(),
            n: resolve_practice_n(set.quiz_practice_n),
            ..Default::default()
        }
    }

    /// la domanda passa i filtri di materia, unità e tipo (la fonte si controlla a parte)
    fn keep_scope(&self, content: &Content, q: &Question) -> bool {
        if (q.kind == QKind::Mcq && self.no_mcq) || (q.kind == QKind::Fill && self.no_fill) {
            return false;
        }
        let Some(sub) = content.subject_of_topic(&q.topic) else { return false };
        if !self.subjects.contains(&sub.id) {
            return false;
        }
        if sub.units.iter().any(|u| self.units.contains(&u.id)) {
            return content.unit_of_topic(&q.topic).is_some_and(|u| self.units.contains(&u.id));
        }
        true
    }

    fn keep(&self, content: &Content, q: &Question) -> bool {
        self.keep_scope(content, q) && !self.off_sources.contains(&q.source_group())
    }
}

/// Il controller dà al motore della sincronizzazione accesso agli archivi degli esami.
impl p2p::Host for Ctrl {
    fn offers(&self) -> Vec<p2p::ExamOffer> {
        self.exams
            .exams
            .iter()
            .map(|e| {
                let st = self.exam_store(&e.id);
                let shareable = st.mirror_path("content/syllabus.json").is_some_and(|p| vfs::exists(&p));
                let version = if shareable { prep_core::pack::content_version(&st) } else { String::new() };
                p2p::ExamOffer { id: e.id.clone(), name: e.name.clone(), version, shareable }
            })
            .collect()
    }

    fn progress_files(&self, exam: &str) -> Option<Vec<(String, String)>> {
        self.exams.get(exam)?;
        let mirror = self.exam_store(exam).root.join("mirror");
        let mut v = Vec::new();
        for f in vfs::walk_files(&mirror.join("progress")) {
            let Ok(rel) = f.strip_prefix(&mirror) else { continue };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if p2p::shareable_path(&rel) {
                if let Ok(b) = vfs::read(&f) {
                    v.push((rel, p2p::sha256_hex(&b)));
                }
            }
        }
        Some(v)
    }

    /// Solo i percorsi (riepilogo a ogni presentazione): senza leggere i file.
    fn progress_paths(&self, exam: &str) -> Option<Vec<String>> {
        self.exams.get(exam)?;
        let mirror = self.exam_store(exam).root.join("mirror");
        Some(
            vfs::walk_files(&mirror.join("progress"))
                .into_iter()
                .filter_map(|f| f.strip_prefix(&mirror).ok().map(|r| r.to_string_lossy().replace('\\', "/")))
                .filter(|rel| p2p::shareable_path(rel))
                .collect(),
        )
    }

    fn read_file(&self, exam: &str, path: &str) -> Option<Vec<u8>> {
        self.exams.get(exam)?;
        vfs::read(&self.exam_store(exam).mirror_path(path)?).ok()
    }

    fn write_file(&mut self, exam: &str, path: &str, bytes: &[u8]) -> bool {
        if self.exams.get(exam).is_none() || serde_json::from_slice::<serde_json::Value>(bytes).is_err() {
            return false;
        }
        let st = self.exam_store(exam);
        if st.mirror_path(path).is_some_and(|p| vfs::exists(&p)) {
            return false;
        }
        // con GitHub acceso i progressi arrivati da un altro dispositivo vanno anche nel repository
        // (se c'erano già, l'invio li trova e passa oltre)
        if self.sync_configured() && !st.index().files.contains_key(path) {
            let id = format!("p2p-{}", path.replace(['/', '.'], "_"));
            return st.record_file(&id, path.to_string(), bytes.to_vec(), "progressi da un altro dispositivo").is_ok();
        }
        st.write_mirror(path, bytes).is_ok()
    }

    fn pack(&mut self, exam: &str) -> Result<Vec<u8>, String> {
        self.exams.get(exam).ok_or("esame non installato")?;
        let st = self.exam_store(exam);
        let label =
            prep_core::pack::last_import(&st).map(|i| i.label).unwrap_or_else(|| "da un altro dispositivo".into());
        prep_core::pack::build(&st.root.join("mirror"), &label).map(|(b, _)| b)
    }

    fn import_pack(&mut self, bytes: &[u8]) -> Result<String, String> {
        let (id, name) = prep_core::pack::exam_of(bytes)?;
        let st = self.exam_store(&id);
        let _ = vfs::create_dir_all(&st.root.join("mirror"));
        prep_core::pack::import(&st, bytes)?;
        self.exams.add(&id, &name);
        let _ = self.exams.save(&self.store.base);
        Ok(name)
    }

    fn import_pack_for(&mut self, expected_exam: &str, bytes: &[u8]) -> Result<String, String> {
        let (id, _) = prep_core::pack::exam_of(bytes)?;
        if id != expected_exam {
            return Err(format!("il pacchetto ricevuto riguarda «{id}» invece di «{expected_exam}»"));
        }
        self.import_pack(bytes)
    }
    fn profile(&self) -> Option<p2p::Profile> {
        let s = self.store.settings();
        // una foto messa prima che si sincronizzasse vale come la più vecchia possibile
        let at = if s.photo_at == 0 && !s.photo.is_empty() { 1 } else { s.photo_at };
        let locker = Some(s.locker()).filter(|l| l.at > 0);
        Some(p2p::Profile {
            locker,
            photo: s.photo,
            at,
            uid: s.user_id,
            prev: s.prev_ids,
            uid_since: s.user_id_since,
            groups: self.groups.refs(),
            left: self.groups.left.clone(),
            study: Some(self.study_log.own()),
            device: Self::device_label().to_string(),
            agenda: Some(self.agenda.clone()),
        })
    }
}

/// Evento di un collegamento diretto consegnato sul thread dell'interfaccia (vedi `direct`).
pub(crate) fn on_direct_event(sess: usize, gen: u64, peer: String, ev: crate::direct::DirectEvent) {
    with_ctrl(|c| c.direct_event(Sess::from_index(sess), gen, peer, ev));
}

/// Modalità dimostrativa: un PDF «scelto» per uno strumento («split», «text» o «ocr»).
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_pdf(tool: &str, path: &str) {
    with_ctrl(|c| {
        c.pdf_pick = Some(match tool {
            "split" => pdftools::PdfTool::Split,
            "ocr" => pdftools::PdfTool::Ocr,
            _ => pdftools::PdfTool::Text,
        });
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if let Ok(b) = std::fs::read(path) {
            let dir = c.store.base.join("import");
            let _ = vfs::create_dir_all(&dir);
            let _ = vfs::write(&dir.join(format!("file-1--{name}")), &b);
        }
    });
}

/// Modalità dimostrativa: il proprio profilo nel gruppo.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_profile_me() {
    with_ctrl(|c| {
        c.profile_sel = Some(c.user_id());
        c.refresh_group();
    });
}

/// Modalità dimostrativa: il volo di fine giornata, e il foglio con una strada già pronta.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_volo() {
    with_ctrl(|c| c.volo_prova());
}

#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_sday_pronta(json: &[u8]) {
    with_ctrl(|c| c.sday_prova_pronta(json));
}

/// Modalità dimostrativa: «Quando ci sei?» per la settimana di `d`, e le risposte dei compagni.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_sday_quando(d: Option<chrono::NaiveDate>) {
    with_ctrl(|c| c.sday_prova_quando(d));
}

#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_sday_risposte() {
    with_ctrl(|c| c.sday_prova_risposte());
}

/// Modalità dimostrativa: un tratto come study day di oggi.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_sday(json: &[u8]) {
    with_ctrl(|c| c.sday_prova(json));
}

/// Modalità dimostrativa: l'intro in prima persona della vista a pixel.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_px_intro() {
    with_ctrl(|c| c.px_intro_req = true);
}

/// Modalità dimostrativa: la domanda della ripartenza dopo due giorni fermi (tre pulsanti).
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_restart_ask() {
    with_ctrl(|c| {
        c.open_dialog(
            Dialog::Restart,
            "Sei stato fermo 2 giorni",
            "Ricalibra: rifaccio il piano da oggi all'appello; se il tempo non basta tolgo prima gli argomenti che pesano meno e quelli sopra il 70%.\n\nSposta e basta: le domande saltate vanno sui prossimi giorni, dove c'è posto.",
            "Ricalibra",
        );
        c.ui().global::<AppState>().set_dialog_alt(ss("Sposta e basta"));
    });
}

/// Modalità dimostrativa: mette la risposta giusta nella domanda corrente (poi `confirm`).
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_right() {
    with_ctrl(|c| c.fill_right());
}

/// Modalità dimostrativa: la domanda sulle ore dell'ultima sessione.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_worked() {
    with_ctrl(|c| {
        if let Some(start) = c.study_log.past.last().map(|p| p.start) {
            c.ask_worked(start);
        }
    });
}

/// Modalità dimostrativa: vetrina degli effetti delle monoposto.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_fx(stage: u8) {
    with_ctrl(|c| {
        c.fx_demo = true;
        c.fx_stage = stage;
        c.refresh_group();
    });
}

/// Modalità dimostrativa: il podio all'avvio con sei membri finti nel gruppo attivo.
/// `week`, `month`, `day`, `alone` (senza membri finti: il riepilogo personale); con un numero
/// dopo (`week2`) solo tanti compagni finti.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_podium(arg: &str) {
    use prep_core::group::{Hist, Member, Status, HIST_DAYS};
    // «week», «week2» (due altri in gara), «day», «alone» (da soli, con la propria settimana)
    let kind = arg.trim_end_matches(|c: char| c.is_ascii_digit());
    let n: usize = arg[kind.len()..].parse().unwrap_or(6);
    with_ctrl(|c| {
        let today = Local::now().date_naive();
        let now = Utc::now().timestamp();
        if kind == "alone" {
            let (from, _) = prep_core::podium::range(prep_core::podium::Kind::Week, today);
            for i in 0..7 {
                if i == 3 {
                    continue;
                }
                let d = (from + chrono::Duration::days(i)).format("%Y-%m-%d").to_string();
                c.study_log.days.insert(d.clone(), 3600 + i as u64 * 900);
                c.study_log.pts.insert(d, 4000.0 + i as f64 * 900.0);
            }
        } else if let Some(g) = c.groups.active_mut() {
            if kind == "month" {
                // anche tu in gara nel mese appena finito
                let (from, to) = prep_core::podium::range(prep_core::podium::Kind::Month, today);
                let mut d = from;
                while d <= to {
                    let k = d.format("%Y-%m-%d").to_string();
                    c.study_log.days.insert(k.clone(), 5200);
                    c.study_log.pts.insert(k, 6600.0);
                    d += chrono::Duration::days(1);
                }
            }
            let mut people: Vec<(String, u32, u32)> = [
                ("Giulia", 0xffe5484d, 7400),
                ("Marco", 0xff2fb36d, 6600),
                ("Sara", 0xfff2a33a, 5100),
                ("Luca", 0xffb48cff, 4300),
                ("Anna", 0xff14b8a6, 3000),
                ("Pietro", 0xffc7cbd3, 1600),
            ]
            .iter()
            .map(|(a, b, c)| (a.to_string(), *b, *c))
            .collect();
            // più di sei: altri compagni finti
            for e in 0..n.saturating_sub(6) {
                people.push((
                    format!("Extra {}", e + 1),
                    [0xff00acc1, 0xfff06292, 0xff8e24aa, 0xfffb8c00][e % 4],
                    1400 - 80 * e as u32,
                ));
            }
            for (k, (name, color, avg)) in people.iter().enumerate().take(n) {
                let secs: Vec<u32> =
                    (0..HIST_DAYS as u32).map(|i| avg * (3 + (i * 7 + k as u32 * 3) % 5) / 5).collect();
                let pts = secs.iter().map(|x| x * 13 / 10).collect();
                let (skin, abiti) = [
                    ("drago", "cowboy,hawaii,,jeans,cowboy,,,olivastra"),
                    ("kart", "berretto,felpa,cuffie,mimetici,ginnastica,,,ambrata"),
                    ("gabbiano", "mago,smoking,mantello,eleganti,eleganti,,,rosata"),
                    ("moto", ",pelle,,jeans,,,,porcellana"),
                    ("unicorno", "corona,righe,ali,zampa,tacchi,,,bronzo"),
                    ("trattore", "cantiere,canotta,,larghi,gomma,,,mogano"),
                ][k % 6];
                let status = Status {
                    name: name.to_string(),
                    color: *color,
                    skin: skin.into(),
                    abiti: abiti.into(),
                    hist: Some(Hist { day: today.format("%Y-%m-%d").to_string(), secs, pts, ..Default::default() }),
                    ..Default::default()
                };
                g.members
                    .insert(format!("demo{k}"), Member { status, last_seen: now - 3600, devices: Default::default() });
            }
        }
        let mut s = c.store.settings();
        prep_core::podium::mark(&mut s.podium_seen, today);
        match kind {
            "day" => s.podium_seen.day.clear(),
            "month" => {
                s.podium_seen.month.clear();
                s.podium_seen.gp_tried.clear();
            }
            _ => s.podium_seen.week.clear(),
        }
        let _ = c.store.save_settings(&s);
        c.podium_check();
    });
}

/// Modalità dimostrativa: premiazione ferma al tempo della scena (secondi; «fz» = a metà del
/// fermo immagine del foto finish).
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_gp_at(arg: &str) {
    with_ctrl(|c| c.festa_hold(if arg == "fz" { None } else { Some(arg.parse().unwrap_or(0.0)) }));
}

/// Modalità dimostrativa: un'immagine scelta come foto profilo (apre il ritaglio).
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn demo_photo(kind: &str, bytes: &[u8]) {
    with_ctrl(|c| c.photo_imported(kind, bytes));
}

/// Evento del collegamento Bluetooth (Android, vedi `BtLink.java`).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn on_bt_event(kind: i32, text: String, data: Vec<u8>) {
    with_ctrl(|c| c.bt_event(kind, text, data));
}

/// L'app torna in primo piano (Android): i relay si verificano subito (vedi `Ctrl::relays_wake`).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn on_resumed() {
    let _ = slint::invoke_from_event_loop(|| {
        with_ctrl(|c| {
            c.ui().global::<AppState>().set_foreground(true);
            c.hold_skew(Ctrl::now_secs());
            c.relays_wake();
            let (w, h, foot) = c.px_size;
            if c.ui().global::<AppState>().get_page() == P_GROUP && w >= 1.0 && h >= 1.0 {
                c.px_ping(w, h, foot);
            }
            c.read_hidden = false;
            c.read_last = None;
            c.touched();
            c.updates_check();
            // «Rimuovi animazioni» può essere cambiata mentre l'app era in sottofondo
            c.apply_reduce_motion();
            // permessi del pedaggio appena dati
            c.refresh_nudge();
        })
    });
}

/// L'app va in sottofondo (Android): da qui può essere chiusa senza preavviso, quindi il segnale
/// di ripiego della vista a pixel si spegne (vedi `Ctrl::px_guard_clear`).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn on_paused() {
    let _ = slint::invoke_from_event_loop(|| {
        with_ctrl(|c| {
            c.ui().global::<AppState>().set_foreground(false);
            c.hold_skew(Ctrl::now_secs());
            c.px_timer.stop();
            c.px_guard_clear()
        })
    });
}

/// Evento di rete consegnato sul thread dell'interfaccia (vedi `net`).
pub(crate) fn on_net_event(ev: crate::net::NetEvent) {
    with_ctrl(|c| c.net_event(ev));
}

thread_local! {
    static CTRL: RefCell<Option<Rc<RefCell<Ctrl>>>> = const { RefCell::new(None) };
}

#[track_caller]
fn with_ctrl(f: impl FnOnce(&mut Ctrl)) {
    // PREP_TIMING=1: segnala sul terminale le azioni che bloccano l'interfaccia più di 8 ms
    #[cfg(not(target_arch = "wasm32"))]
    let (start, at) = (std::time::Instant::now(), std::panic::Location::caller());
    CTRL.with(|c| {
        if let Some(rc) = c.borrow().as_ref() {
            if let Ok(mut ctrl) = rc.try_borrow_mut() {
                f(&mut ctrl);
            }
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        static TIMING: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        if ms > 8.0 && *TIMING.get_or_init(|| std::env::var_os("PREP_TIMING").is_some()) {
            eprintln!("lento: {ms:.0} ms da {}:{}", at.file(), at.line());
        }
    }
}

impl Ctrl {
    fn ui(&self) -> AppWindow {
        self.ui.upgrade().expect("finestra")
    }

    fn reload_content(&mut self) {
        let files = self.store.content_files(crate::bundled::BUNDLED);
        self.from_repo = self.store.index().synced_once;
        self.content = Content::from_files(files.iter().map(|(a, b)| (a.as_str(), b.as_str())));
        if self.content.syllabus.is_none() {
            // contenuti installati rotti (o esame ancora da definire): quelli inclusi nell'app, se
            // ci sono; gli strumenti del pacchetto restano (si possono aggiungere prima dell'esame)
            self.content = Content::from_files(crate::bundled::BUNDLED.iter().copied());
            if self.content.tools.is_empty() {
                let dir = self.store.root.join("mirror").join("content").join("tools");
                let files: Vec<(String, String)> = vfs::list_dir(&dir)
                    .into_iter()
                    .filter_map(|p| {
                        let name = p.file_name()?.to_string_lossy().to_string();
                        Some((format!("content/tools/{name}"), vfs::read_to_string(&p).ok()?))
                    })
                    .collect();
                let mut warn = Vec::new();
                self.content.tools =
                    prep_core::tools::from_files(files.iter().map(|(a, b)| (a.as_str(), b.as_str())), &mut warn);
            }
            self.from_repo = false;
        }
        if self.content.syllabus.is_none() {
            // nessun esame: la Home invita a importare un pacchetto
            self.content.syllabus = Some(prep_core::model::Syllabus::empty());
        }
        // completamenti contestati: le risposte accettate valgono come quelle del pacchetto
        self.store.accepted().apply_to_content(&mut self.content);
        // gli appelli in uso sono quelli dell'agenda; da parte restano quelli del pacchetto
        let dates = &self.content.syllabus().exam.dates;
        self.pack_dates = dates.iter().map(|d| (d.label.clone(), d.date.clone())).collect();
        self.agenda_packs();
    }

    fn reload_progress(&mut self) {
        let (mut sessions, _errs) = self.store.sessions();
        // contestazioni arrivate da un altro dispositivo o appena fatte: valgono subito
        self.accepted = self.store.accepted();
        self.rejected = self.store.rejected();
        self.accepted.apply_to_content(&mut self.content);
        self.accepted.apply_to_sessions(&mut sessions, &self.content, &self.content.syllabus().exam.clone());
        self.sessions = sessions;
        self.assessment = self.store.assessment();
        self.history = build_history(&self.sessions);
        for (id, on) in &self.pending_flags {
            if *on {
                self.history.flagged.insert(id.clone());
            } else {
                self.history.flagged.remove(id);
            }
        }
        self.progress = compute(&self.content, &self.history, self.assessment.as_ref());
    }

    fn toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        if std::env::var("PREP_DEMO").is_ok() {
            eprintln!("TOAST {msg}");
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_toast_kind(classify_toast_kind(&msg));
        st.set_toast(ss(&msg));
        st.set_toast_seq(st.get_toast_seq().wrapping_add(1));
        let weak = self.ui.clone();
        self.toast_timer.start(TimerMode::SingleShot, Duration::from_millis(4000), move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<AppState>().set_toast(ss(""));
            }
        });
    }

    // ---------- rendering ----------

    fn refresh_all(&mut self) {
        self.refresh_feedback();
        self.refresh_home();
        self.refresh_study();
        self.refresh_unit();
        self.refresh_flags();
        self.refresh_quiz_setup();
        self.refresh_simlog();
        self.refresh_settings_info();
        self.share_legacy_goals();
        self.refresh_goals();
        self.write_reminder();
    }

    // ---------- navigazione ----------

    fn set_page(&mut self, page: i32) {
        self.touched();
        if page != P_FLAGS && page != P_RESULTS {
            self.flush_flags();
        }
        let ui = self.ui();
        // un quiz o le flashcard partono da qui: finiti (o messi in pausa) si torna qui
        let cur = ui.global::<AppState>().get_page();
        // dal lettore aperto durante il quiz (formulario, «Se vuoi approfondire») si torna al quiz:
        // non è un quiz nuovo, la pagina di ritorno resta quella di prima
        let back_to_quiz = cur == P_READER && self.reader.as_ref().is_some_and(|r| r.return_page == page);
        if (page == P_QUIZ || page == P_CARDS) && !matches!(cur, P_QUIZ | P_CARDS | P_RESULTS) && !back_to_quiz {
            self.session_return = Some(cur);
        }
        ui.global::<AppState>().set_fab_open(false);
        ui.global::<AppState>().set_fab_mini(false);
        ui.global::<AppState>().set_page(page);
    }

    fn go_tab(&mut self, tab: i32) {
        let ui = self.ui();
        ui.global::<AppState>().set_tab(tab);
        self.studia_sub = None;
        self.setting_back = None;
        self.set_page(tab_page(tab));
    }

    /// Pagina a cui tornare finito (o messo in pausa) un quiz o un mazzo di flashcard: quella da
    /// cui era partito (piano di oggi, obiettivi, unità, libro…), altrimenti [`Ctrl::tab_return`].
    fn session_end_page(&mut self) -> i32 {
        match self.session_return.take() {
            Some(p) if !matches!(p, P_QUIZ | P_CARDS | P_RESULTS) => {
                if p == P_UNIT {
                    self.refresh_unit();
                }
                p
            }
            _ => self.tab_return(),
        }
    }

    /// Pagina a cui tornare finita una sessione: la pagina di Studia da cui si era partiti
    /// (quiz, flashcard) o quella principale della destinazione.
    fn tab_return(&self) -> i32 {
        let tab = self.ui().global::<AppState>().get_tab();
        match self.studia_sub {
            Some(p) if tab == 1 => p,
            _ => tab_page(tab),
        }
    }

    /// Apre una pagina di Studia (quiz, flashcard) restando nella destinazione Studia.
    fn open_sub(&mut self, page: i32) {
        let ui = self.ui();
        ui.global::<AppState>().set_tab(1);
        self.studia_sub = Some(page);
        self.set_page(page);
    }

    pub(super) fn practice_n(&self) -> usize {
        resolve_practice_n(self.store.settings().quiz_practice_n)
    }

    /// Apre una sezione delle Opzioni dalla scheda «Tu» o da «Home».
    fn open_setting(&mut self, sec: i32) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let return_tab = st.get_tab();
        st.set_settings_sec(sec);
        self.setting_back = Some((return_tab, sec));
        self.refresh_settings_info();
        self.set_page(P_SETTINGS);
    }

    fn back(&mut self) -> bool {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        if self.dialog.is_some() {
            self.close_dialog();
            return true;
        }
        if self.crop.is_some() {
            self.crop_cancel();
            return true;
        }
        // aggiornamento obbligatorio, note legali e premiazioni: non si saltano
        if (st.get_update_required() && !st.get_update_version().is_empty())
            || st.get_legal_visible()
            || st.get_pod_visible()
            || ui.global::<crate::Festa>().get_gp_visible()
        {
            return false;
        }
        if self.back_sheets() {
            return true;
        }
        if st.get_rd_math_open() {
            st.set_rd_math_open(false);
            return true;
        }
        if st.get_sim_src_open() {
            self.sim_src_close(false);
            return true;
        }
        if st.get_gp_src_open() {
            self.gp_src_close();
            return true;
        }
        if st.get_sw_open() {
            self.sim_w_close(false);
            return true;
        }
        if st.get_sh_open() {
            self.sim_shape_close(false);
            return true;
        }
        // il menu di gestione della Squadra (⋮) si chiude
        if st.get_grp_manage() && st.get_page() == P_GROUP {
            st.set_grp_manage(false);
            st.set_sheet_open(false);
            return true;
        }
        // la gara a tutta pagina (solo se la si sta guardando): si torna alla pagina Squadra
        if st.get_px_full() && st.get_page() == P_GROUP {
            st.set_px_full(false);
            return true;
        }
        // impostazioni della concentrazione aperte (anche senza averla attivata): si chiudono
        if st.get_focus_open() {
            self.focus_setup(false);
            return true;
        }
        match st.get_page() {
            P_QUIZ => {
                if self.quiz.as_ref().is_some_and(|q| q.is_exam()) {
                    self.open_dialog(
                        Dialog::QuitQuiz,
                        "Uscire dalla simulazione?",
                        "In pausa si ferma anche il timer, e la riprendi da qui. Eliminandola le risposte non vengono salvate.",
                        "Elimina la prova",
                    );
                } else {
                    self.open_dialog(
                        Dialog::QuitQuiz,
                        "Uscire dal quiz?",
                        "In pausa lo riprendi da dove eri arrivato. Terminandolo restano le risposte già confermate.",
                        "Termina e salva",
                    );
                }
                self.ui().global::<AppState>().set_dialog_alt(ss("Pausa"));
                true
            }
            P_RESULTS => {
                self.results_close();
                true
            }
            P_CARDS => {
                self.cards_close();
                true
            }
            P_TOOL if st.get_tl_sel() != -1 => {
                // prima si chiude la scheda della casella (o la guida)
                st.set_tl_sel(-1);
                true
            }
            P_CONTENTS if st.get_ct_sheet() != 0 => {
                st.set_ct_sheet(0);
                true
            }
            P_UNIT | P_TOOL => {
                self.set_page(P_STUDY);
                true
            }
            P_READER => {
                if st.get_rd_toc_visible() {
                    st.set_rd_toc_visible(false);
                } else {
                    let ret = self.reader.as_ref().map(|r| r.return_page).unwrap_or(P_STUDY);
                    self.set_page(ret);
                    self.reader = None;
                }
                true
            }
            P_FEEDBACK if self.feedback_from_settings => {
                self.feedback_from_settings = false;
                self.set_page(P_SETTINGS);
                true
            }
            P_FEEDBACK if self.results.is_some() => {
                self.set_page(P_RESULTS);
                true
            }
            P_CONTENTS => {
                self.set_page(P_SETTINGS);
                true
            }
            // nel creatore: prima si chiude l'editor del file
            P_CREATOR if st.get_cr_open() => {
                self.creator_close();
                true
            }
            P_CREATOR => {
                self.go_tab(0);
                true
            }
            P_SIMLOG => {
                self.set_page(self.tab_return());
                true
            }
            P_LOCKER => {
                self.locker_close();
                true
            }
            P_CAL => {
                self.cal_close();
                true
            }
            P_PDFTOOLS => {
                // si torna da dove si era venuti (guida o contenuti)
                self.set_page(self.pdf_return);
                true
            }
            // «Novità e note legali» e «Rami del repository» aperti da «Contenuti e backup»: si torna lì
            P_SETTINGS
                if matches!(st.get_settings_sec(), 7 | 8)
                    && self.setting_back.is_none_or(|(_, entry)| entry != st.get_settings_sec()) =>
            {
                st.set_settings_sec(4);
                true
            }
            // sezione aperta da «Tu» o da «Home»: si torna alla scheda di partenza
            P_SETTINGS if self.setting_back.is_some() => {
                let tab = self.setting_back.take().map(|(t, _)| t).unwrap_or(3);
                st.set_settings_sec(-1);
                self.go_tab(tab);
                true
            }
            // pagine di Studia: si torna a Studia
            P_FLAGS | P_DECKS => {
                self.go_tab(1);
                true
            }
            // dentro una sezione delle Opzioni: si torna al menu
            P_SETTINGS if st.get_settings_sec() >= 0 => {
                st.set_settings_sec(-1);
                true
            }
            P_HOME => false,
            _ => {
                self.go_tab(0);
                true
            }
        }
    }

    /// Indietro con un foglio, una scheda o un menu aperti: si chiude quello più in alto e la
    /// pagina sotto resta dov'è. Falso se non c'è niente da chiudere.
    fn back_sheets(&mut self) -> bool {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let page = st.get_page();
        if st.get_news_visible() {
            st.set_news_visible(false);
        } else if st.get_sday_open() {
            self.sday_chiudi();
        } else if st.get_fab_open() {
            st.set_fab_open(false);
        } else if st.get_offer_branch() {
            st.set_offer_branch(false);
        } else if st.get_gd_rp_open() {
            st.set_gd_rp_open(false);
        } else if st.get_gd_open() {
            st.set_gd_open(false);
        } else if st.get_inv_open() {
            st.set_inv_open(false);
        } else if st.get_vf_open() {
            self.via_file_action(0);
        } else if st.get_fs_open() {
            self.fs_close(false);
        } else if st.get_side_menu() >= 0 {
            st.set_side_menu(-1);
        } else if st.get_gp_open() {
            st.set_gp_open(false);
            st.set_sheet_open(page == P_GOALS && st.get_pl_day_open());
        } else if st.get_focus_dock_open() {
            st.set_focus_dock_open(false);
            st.set_sheet_open(false);
        } else if st.get_cal_mv_open() || st.get_cal_tm_open() {
            st.set_cal_mv_open(false);
            st.set_cal_tm_open(false);
            st.set_sheet_open(false);
        } else if st.get_ag_call_open() && st.get_ag_open() {
            self.ag_call_end(0);
        } else if st.get_ag_open() {
            self.ag_close();
        } else if st.get_ag_choosing() {
            st.set_ag_choosing(false);
            st.set_sheet_open(false);
        } else if page == P_HOME && st.get_ai_open() {
            st.set_ai_open(false);
            st.set_sheet_open(false);
        } else if page == P_HOME && st.get_exam_menu() {
            st.set_exam_menu(false);
        } else if page == P_GOALS && st.get_gl_add_open() {
            st.set_gl_add_open(false);
            st.set_sheet_open(st.get_pl_day_open());
        } else if page == P_GOALS && st.get_pl_time_open() {
            st.set_pl_time_open(false);
            st.set_sheet_open(false);
        } else if page == P_GOALS && st.get_pl_day_open() {
            self.plan_close_day();
            st.set_sheet_open(false);
        } else if page == P_STUDY && st.get_st_tools_open() {
            st.set_st_tools_open(false);
            st.set_sheet_open(false);
        } else if page == P_GROUP && st.get_grp_circuit_open() {
            st.set_grp_circuit_open(false);
            st.set_sheet_open(false);
        } else if page == P_GROUP && st.get_grp_req_open() {
            st.set_grp_req_open(false);
            st.set_sheet_open(false);
        } else if page == P_GROUP && st.get_grp_pit_open() {
            st.set_grp_pit_open(false);
        } else if page == P_GROUP && st.get_profile_open() {
            self.profile_sel = None;
            self.refresh_group();
        } else if page == P_GROUP && st.get_grp_cal_open() {
            st.set_grp_cal_open(false);
        } else {
            return false;
        }
        true
    }

    fn open_dialog(&mut self, d: Dialog, title: &str, text: &str, ok: &str) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_dialog_single(matches!(d, Dialog::Notice | Dialog::Worked(_)));
        st.set_dialog_mins_max(0);
        self.dialog = Some(d);
        st.set_dialog_title(ss(title));
        st.set_dialog_text(ss(text));
        st.set_dialog_confirm(ss(ok));
        st.set_dialog_alt(ss(""));
        st.set_dialog_visible(true);
    }

    fn close_dialog(&mut self) {
        match self.dialog.take() {
            Some(Dialog::ImportIntent(p)) => {
                let _ = vfs::remove_file(&p);
            }
            Some(Dialog::RepairSuspect(pairs)) => {
                let days: Vec<String> = pairs.into_iter().map(|(d, _)| d).collect();
                self.study_log.dismiss_suspect_phantom(&days);
                let _ = self.study_log.save(&self.store.base);
            }
            _ => {}
        }
        self.ui().global::<AppState>().set_dialog_visible(false);
    }

    fn dialog_ok(&mut self) {
        let d = self.dialog.take();
        self.ui().global::<AppState>().set_dialog_visible(false);
        match d {
            Some(Dialog::QuitQuiz) => {
                let exam = self.quiz.as_ref().is_some_and(|q| q.is_exam());
                if exam {
                    self.quiz = None;
                    self.tick.stop();
                    self.clear_saved_quiz();
                    self.set_page(P_STUDY);
                    self.ui().global::<AppState>().set_tab(1);
                } else {
                    self.finish_quiz();
                }
            }
            Some(Dialog::SubmitExam) => self.finish_quiz(),
            Some(Dialog::DropPaused) => self.close_paused(),
            Some(Dialog::ReplacePaused(next)) => self.replace_paused(*next),
            Some(Dialog::RemoveExam(id)) => self.remove_exam_now(&id),
            Some(Dialog::RemoveSubject(id)) => self.ag_delete_now(&id),
            Some(Dialog::LeaveGroup(code)) => self.group_leave_now(&code),
            Some(Dialog::SdayRecover) => self.sday_recupera(),
            Some(Dialog::Kick(uid)) => self.group_kick_now(&uid),
            Some(Dialog::Crash) => self.crash_report(),
            Some(Dialog::Restart) => self.plan_restart(true),
            Some(Dialog::RemoveContent(p)) => self.contents_remove(&p),
            Some(Dialog::RemoveContents(v)) => self.contents_remove_many(&v),
            Some(Dialog::FocusStart) => self.focus_confirm_again(),
            Some(Dialog::FocusStart2) => self.focus_begin(),
            Some(Dialog::FocusBreak) => self.focus_force_break(),
            Some(Dialog::Worked(start)) => self.worked_ok(start),
            Some(Dialog::TwinStop(dev, since)) => self.stop_twin(dev, since),
            Some(Dialog::Notice) => {}
            Some(Dialog::RepairSuspect(pairs)) => {
                let cut = self.study_log.apply_suspect_phantom(&pairs);
                let _ = self.study_log.save(&self.store.base);
                if cut > 0 {
                    self.hist_sent = 0;
                    self.card_stored.0 = 0;
                    self.force_card_push = true;
                    let now = Self::now_secs();
                    self.group_send();
                    self.group_store_card(now);
                    self.own_card_tick(now, true);
                    self.refresh_today_time();
                    self.refresh_group();
                    self.toast("Ore fantasma rimosse e aggiornate nel gruppo");
                }
            }
            Some(Dialog::JoinInvite(inv)) => {
                self.group_join(&inv);
                self.go_tab(2);
            }
            Some(Dialog::ImportIntent(p)) => self.import_staged_file(p),
            Some(Dialog::Contest { id, given, session }) => self.contest_confirm(id, given, session),
            None => {}
        }
    }

    fn dialog_alt(&mut self) {
        let d = self.dialog.take();
        self.ui().global::<AppState>().set_dialog_visible(false);
        match d {
            Some(Dialog::QuitQuiz) => self.pause_quiz(),
            Some(Dialog::ReplacePaused(_)) => self.resume_quiz(),
            Some(Dialog::Crash) => crate::crash::clear(&self.store.base),
            Some(Dialog::Restart) => self.plan_restart(false),
            Some(Dialog::ImportIntent(p)) => {
                let _ = vfs::remove_file(&p);
            }
            _ => {}
        }
    }

    // ---------- segnalazione degli errori ----------

    /// All'avvio: se la sessione precedente si è chiusa per un errore, propone di segnalarlo.
    fn crash_check(&mut self) {
        if self.dialog.is_some() || self.ui().global::<AppState>().get_legal_visible() {
            return;
        }
        if crate::crash::pending(&self.store.base).is_some() {
            self.open_dialog(Dialog::Crash, "L'app si è chiusa per un errore", report::CRASH_TEXT, "Segnala");
            self.ui().global::<AppState>().set_dialog_alt(ss("Non segnalare"));
        }
    }

    fn crash_report(&mut self) {
        if let Some((_, report)) = crate::crash::pending(&self.store.base) {
            self.crash_send(report);
        }
    }
}

/// Tracciato SVG della barra ondulata: una sinusoide da `x0` a `x1` (pixel logici) centrata
/// su `cy`, che scorre con `phase` (0..1 di lunghezza d'onda). Gli estremi arrotondati li
/// aggiunge il tratto (`stroke-line-cap: round`). Un tratto molto corto ha ampiezza ridotta,
/// così all'inizio la barra non è uno scarabocchio.
pub(crate) fn wave_path(x0: f32, x1: f32, cy: f32, amp: f32, wl: f32, phase: f32) -> String {
    use std::fmt::Write;
    let wl = wl.max(4.0);
    let len = (x1 - x0).max(0.0);
    if len < 0.5 {
        return format!("M {x0:.2} {cy:.2} L {:.2} {cy:.2}", x0 + 0.01);
    }
    let a = amp * (len / wl).min(1.0);
    let k = std::f32::consts::TAU / wl;
    // inizio e fine netti (Traguardo): l'onda parte piatta dal tappo, cresce, e torna piatta
    // prima della fine della parte fatta
    let ramp = (wl * 0.6).min(len * 0.3).max(0.01);
    let env = |x: f32| {
        let t = ((x - x0).min(x1 - x) / ramp).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let y = |x: f32| cy - a * env(x) * (k * (x - x0) - std::f32::consts::TAU * phase).sin();
    let step = (wl / 20.0).max(1.5);
    let n = (len / step).ceil().max(1.0) as usize;
    let mut s = String::with_capacity(n * 16 + 16);
    let _ = write!(s, "M {x0:.2} {:.2}", y(x0));
    for i in 1..=n {
        let x = x0 + len * i as f32 / n as f32;
        let _ = write!(s, " L {x:.2} {:.2}", y(x));
    }
    s
}

/// Lavoro lungo (sincronizzazione, importazione) fuori dal thread dell'interfaccia. Nel browser
/// non ci sono thread: lo si esegue subito (il risultato arriva comunque con invoke_from_event_loop).
fn spawn_background(f: impl FnOnce() + Send + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(f);
    #[cfg(target_arch = "wasm32")]
    f();
}

fn short_date(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string())
        .unwrap_or_else(|_| iso.to_string())
}

/// Pacchetto più recente nella cartella Download (desktop).
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn newest_pack_download() -> Option<PathBuf> {
    let dirs = crate::desktop_files::downloads_dirs();
    dirs.iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|rd| rd.flatten().map(|e| e.path()))
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            n.ends_with(".json.gz")
        })
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

fn device_name() -> String {
    if cfg!(target_os = "android") {
        "android".into()
    } else {
        "desktop".into()
    }
}

pub fn run(data_dir: PathBuf) -> Result<(), slint::PlatformError> {
    crate::crash::install(&data_dir);
    // Android: file lasciati in export/ da un salvataggio interrotto (un backup può contenere chiavi)
    #[cfg(target_os = "android")]
    for f in vfs::list_dir(&data_dir.join("export")) {
        let _ = vfs::remove_file(&f);
    }
    // computer: un blocco di concentrazione non ancora scaduto (app chiusa a forza, riavvio) riprende
    #[cfg(target_os = "linux")]
    crate::deskfocus::init(&data_dir);
    // Linux: copia e incolla con il protocollo Wayland standard (anche nel Flatpak)
    #[cfg(target_os = "linux")]
    if let Ok(p) = crate::wl_clipboard::WaylandClipboardPlatform::new() {
        let _ = slint::platform::set_platform(Box::new(p));
    }
    let ui = AppWindow::new()?;
    #[cfg(target_arch = "wasm32")]
    crate::web::fit_window(&ui);
    let content = Content::from_files(crate::bundled::BUNDLED.iter().copied());
    // un archivio per esame; al primo avvio i dati della versione a esame unico passano al loro esame
    let exams = prep_core::exams::prepare(&data_dir, content.syllabus.as_ref());
    let store = Store::open_in(&data_dir, prep_core::exams::dir(&data_dir, &exams.active)).expect("cartella dati");
    let progress = compute(&content, &History::default(), None);
    let qz = QuizSetup::with_sources(&store.settings());
    let ag_subject = store.settings().subject;
    let ctrl = Rc::new(RefCell::new(Ctrl {
        ui: ui.as_weak(),
        store,
        content,
        sessions: vec![],
        history: History::default(),
        assessment: None,
        progress,
        from_repo: false,
        unit_id: String::new(),
        quiz: None,
        cards: None,
        results: None,
        pending_flags: BTreeMap::new(),
        dialog: None,
        reader: None,
        gp_refs: Vec::new(),
        fb_item: None,
        last_save: Instant::now(),
        syncing: false,
        sync_since: None,
        sync_verbose: false,
        plan: None,
        plan_sel: vec![],
        plan_extra: vec![],
        sched: None,
        sched_prop: None,
        sched_variant: 0,
        sched_week_off: 0,
        cal: Default::default(),
        pack_dates: Vec::new(),
        sched_day: None,
        sched_dirty: false,
        plan_minutes: None,
        plan_sim: None,
        plan_auto: None,
        plan_synced: None,
        feedback_from_settings: false,
        periodic: None,
        tool: None,
        tl_values: Vec::new(),
        ct_pending: None,
        result_perm: Default::default(),
        tick: Timer::default(),
        import_timer: Timer::default(),
        importing: false,
        toast_timer: Timer::default(),
        flag_timer: Timer::default(),
        qz,
        exams,
        p2p: None,
        share: None,
        group: None,
        groups: prep_core::group::Groups::load(&data_dir),
        study_log: prep_core::group::StudyLog::load(&data_dir),
        agenda: prep_core::agenda::Agenda::load(&data_dir),
        ag_subject,
        ag_draft: None,
        last_exam: String::new(),
        study_state: prep_core::group::State::Idle,
        study_auto: false,
        auto: Default::default(),
        study_since: None,
        study_seg: None,
        pit_since: None,
        last_doing: String::new(),
        circuit_shown: None,
        race_view: None,
        cars_model: Rc::new(VecModel::default()),
        map: Default::default(),
        map_seen: Default::default(),
        map_look: None,
        crews: BTreeMap::new(),
        session_return: None,
        sim_src_draft: None,
        sim_shape: None,
        fsheet: None,
        fs_gen: 0,
        sim_src_sid: String::new(),
        focus_twin_session: -1,
        focus_resumed: None,
        reading_pending: Default::default(),
        read_last: None,
        read_key: None,
        read_active: Instant::now(),
        read_frac: 0.0,
        read_hidden: false,
        focus_orphan_since: 0,
        car_track: std::collections::HashMap::new(),
        cars_at: None,
        pit_cache: None,
        photos: BTreeMap::new(),
        crop: None,
        photo_asked: BTreeMap::new(),
        photo_sent: BTreeMap::new(),
        ping_sent: BTreeMap::new(),
        info_sent: 0,
        join_req_sent: 0,
        uid_cache: None,
        focus_apps: Vec::new(),
        #[cfg(target_os = "linux")]
        focus_pill: None,
        focus_loading: false,
        focus_confirm: None,
        photo_src: BTreeMap::new(),
        group_period: prep_core::group::Period::Today,
        group_timer: Timer::default(),
        group_last_send: 0,
        race_sig: String::new(),
        race_mult: 0,
        groups_dirty: false,
        groups_saved: 0,
        hist_sent: 0,
        cards_sent: 0,
        card_stored: (0, prep_core::group::State::Idle),
        cards_due: 0,
        snap: (0, String::new()),
        own_card: (0, String::new()),
        own_cards: BTreeMap::new(),
        sync_now_at: 0,
        via_file: None,
        export_ask: String::new(),
        gcal_month: false,
        gcal_off: 0,
        gcal_sel: None,
        podium_queue: Default::default(),
        podium_cur: None,
        podium_wait: 0,
        intro_done: false,
        festa: None,
        festa_timer: Timer::default(),
        px: None,
        px_timer: Timer::default(),
        px_size: (0.0, 0.0, 0.0),
        sday: Default::default(),
        px_seen: None,
        px_intro_req: false,
        px_go: None,
        ghost: None,
        skin_previews: None,
        skin_thumbs: std::collections::HashMap::new(),
        locker: None,
        locker_return: P_TU,
        fx_demo: false,
        fx_stage: 0,
        focus_query: String::new(),
        cam_follow: None,
        locker_tell: 0,
        cam_other: None,
        cam_me_on: false,
        px_fallback: false,
        profile_sel: None,
        posa: None,
        pdf_pick: None,
        pdf_return: P_HOME,
        studia_sub: None,
        setting_back: None,
        ocr_stop: Default::default(),
        results_from_log: false,
        rush_line: None,
        skip_line: None,
        quiz_pts: None,
        evening: None,
        touch: (0, false),
        results_title: String::new(),
        accepted: Default::default(),
        rejected: Default::default(),
        groups_sig: String::new(),
        session_start: 0,
        twin: None,
        twin_stop: None,
        joined_twin: None,
        gdiag: Default::default(),
        group_live: false,
        sync_live: false,
        skew_hold_until: 0,
        force_card_push: false,
        sync_warned_at: 0,
        started_at: Ctrl::now_secs(),
        suspect_prompted: false,
        sync_cache_checked: false,
        own_devs: BTreeMap::new(),
        own_skew: BTreeMap::new(),
        pending_overlap: BTreeMap::new(),
        heat_back: [0; 3],
        heat_member: String::new(),
        cal_sel: String::new(),
        run: Default::default(),
        focus_on: false,
        focus_join_until: None,
        racing_others: 0,
        plan_frac: 0.0,
        pb_until: 0,
        pb_day: None,
        pass_until: 0,
        pass_sign: 0,
        last_rank: None,
        study_notified: (0, -1),
        notify_car: String::new(),
        notify_race: String::new(),
        update_url: String::new(),
        gh_branches: Vec::new(),
        exam_minutes: None,
        next_weights: BTreeMap::new(),
        sim_w: None,
        sim_w_kind: 0,
        ct_filter: 0,
        goal_query: String::new(),
        ct_limit: contents::CT_PAGE,
        ct_sel: Default::default(),
        update_version: String::new(),
        update_asset: String::new(),
        update_sha256: None,
        update_sums_url: String::new(),
        update_manifest_url: String::new(),
        update_manifest_sig_url: String::new(),
        my_laps: 0,
        bt: BtState::default(),
        accent: None,
        system_tones: None,
    }));
    CTRL.with(|c| *c.borrow_mut() = Some(ctrl.clone()));
    {
        let mut c = ctrl.borrow_mut();
        c.reload_content();
        c.reload_progress();
        c.load_settings_into_ui();
        c.px_init();
        c.refresh_all();
        c.refresh_exams();
        c.refresh_sessions();
        c.show_legal_if_needed();
        // studio di gruppo: cronometro e circuito ogni secondo, stanza del gruppo attivo
        c.group_timer.start(TimerMode::Repeated, Duration::from_secs(1), || with_ctrl(|c| c.group_tick()));
        c.ui().global::<AppState>().set_focus_available(crate::focus::available());
        // concentrazione ancora attiva (app chiusa dal sistema, telefono riavviato): la sessione
        // di studio riprende da dove era; altrimenti il servizio deve sapere che non ce n'è una
        // (resta solo il blocco a tempo, se non è scaduto), o aspetterebbe un «Termina» invisibile
        c.load_twin_state();
        let today = Local::now().date_naive();
        let cutoff_init = c.study_log.init_repair_cutoff(today);
        let before_ver = c.study_log.repair_ver;
        let repaired = c.study_log.repair_phantom_flushes(&Local);
        let my_dev = c.device_id();
        let (cached_cut, peers_changed) = c.study_log.reconcile_cached_others(&my_dev, today);
        if cutoff_init || c.study_log.repair_ver != before_ver || repaired > 0 || cached_cut > 0 || peers_changed {
            let _ = c.study_log.save(&c.store.base);
            if repaired > 0 || cached_cut > 0 {
                c.force_card_push = true;
                c.refresh_today_time();
            }
        }
        if !c.restore_study_session() {
            crate::focus::session(0);
        }
        c.refresh_focus();
        // colori del tema: scelti in Aspetto, altrimenti di sistema (Android 12+), altrimenti blu
        c.system_tones = crate::system_tones().filter(|t| crate::palette::dyn_roles(t).is_some());
        c.apply_theme();
        c.refresh_profile_photo();
        c.ui().global::<AppState>().set_cars(ModelRc::from(c.cars_model.clone()));
        c.updates_check();
        c.ui().global::<AppState>().set_bt_available(cfg!(target_os = "android"));
        if c.groups.active().is_some() {
            c.group_connect();
        }
        c.refresh_group();
        #[cfg(target_arch = "wasm32")]
        if let Some(inv) = crate::web::take_invite() {
            c.prompt_invite(&inv);
        }
        // collegamento automatico tra dispositivi (sempre attivo se c'è chiave/password salvata)
        if !c.store.settings().p2p_room_key.is_empty() || !c.store.settings().p2p_password.is_empty() {
            c.p2p_connect();
        }
        c.import_timer.start(TimerMode::Repeated, Duration::from_millis(1500), || with_ctrl(|c| c.poll_import()));
    }

    let st = ui.global::<AppState>();
    // ingresso delle pagine (vedi Page in components.slint): scheda dalla barra, avanti o indietro
    st.on_go_tab(|t| {
        with_ctrl(|c| {
            let ui = c.ui();
            let st = ui.global::<AppState>();
            let before = st.get_page();
            st.set_nav_dir(0);
            c.go_tab(t);
            if st.get_page() == before {
                st.set_nav_dir(1);
            }
        })
    });
    st.on_open_sub(|p| with_ctrl(|c| c.open_sub(p)));
    st.on_open_setting(|s| with_ctrl(|c| c.open_setting(s)));
    st.on_back(|| {
        let mut r = false;
        with_ctrl(|c| {
            let ui = c.ui();
            let st = ui.global::<AppState>();
            let before = st.get_page();
            r = c.back();
            if st.get_page() != before {
                st.set_nav_dir(-1);
                // le schede restano ferme; le altre pagine scivolano via a destra
                if !matches!(before, P_HOME | P_STUDY | P_GROUP | P_TU) {
                    st.set_leaving_page(before);
                }
            }
        });
        r
    });
    st.on_select_subject(|s| {
        with_ctrl(|c| {
            c.ui().global::<AppState>().set_current_subject(s);
            c.refresh_study();
        })
    });
    st.on_step_subject(|dir| {
        with_ctrl(|c| {
            let ui = c.ui();
            let st = ui.global::<AppState>();
            let cur = st.get_current_subject().to_string();
            let ids: Vec<String> = c.content.syllabus().subjects.iter().map(|s| s.id.clone()).collect();
            let Some(i) = ids.iter().position(|x| *x == cur) else {
                return;
            };
            let j = i as i64 + dir as i64;
            if j < 0 || j >= ids.len() as i64 {
                return;
            }
            st.set_current_subject(ids[j as usize].as_str().into());
            c.refresh_study();
        })
    });
    st.on_map_shown(|| with_ctrl(|c| c.map_shown()));
    st.on_ribbon(|x0, y0, x1, y1, kind, from, to| {
        ss(prep_px::nastro::path([x0, y0, x1, y1].map(f64::from), kind, from as f64, to as f64))
    });
    st.on_ribbon_at(|x0, y0, x1, y1, t| {
        let (x, y, dir) = prep_px::nastro::at([x0, y0, x1, y1].map(f64::from), t as f64);
        crate::RibbonAt { x: x as f32, y: y as f32, dir: dir as i32 }
    });
    st.on_scallop(|k, r0, r1, turn| ss(prep_px::nastro::scallop(k, r0 as f64, r1 as f64, turn as f64)));
    st.on_unit_map_set(|on| with_ctrl(|c| c.unit_map_set(on)));
    st.on_map_finale(|| with_ctrl(|c| c.map_finale()));
    st.on_open_unit(|u| {
        with_ctrl(|c| {
            c.unit_id = u.to_string();
            c.refresh_unit();
            c.set_page(P_UNIT);
        })
    });
    st.on_start_practice(|kind, id| {
        with_ctrl(|c| {
            let scope = Ctrl::scope_of(&kind, &id);
            let n = c.practice_n();
            // quiz di unità e di argomento: solo le fonti scelte (se tutte spente, tutte)
            let ids = match &scope {
                Scope::Unit(_) | Scope::Topic(_) => {
                    let off = &c.qz.off_sources;
                    let content = &c.content;
                    let ids = select::practice_where(
                        content,
                        &c.history,
                        |q| scope.matches(content, &q.topic) && !off.contains(&q.source_group()),
                        n,
                    );
                    if ids.is_empty() && !off.is_empty() {
                        c.toast("Nessuna domanda dalle fonti scelte: uso tutte le fonti");
                        select::practice(&c.content, &c.history, &scope, n)
                    } else {
                        ids
                    }
                }
                _ => select::practice(&c.content, &c.history, &scope, n),
            };
            let (title, subject, unit) = match &scope {
                Scope::Unit(u) => {
                    let unit = c.content.unit(u);
                    let subj = unit
                        .and_then(|x| x.topics.first())
                        .and_then(|t| c.content.subject_of_topic(&t.id))
                        .map(|s| s.id.clone());
                    (unit.map(|x| format!("U{} {}", x.n, x.name)).unwrap_or_default(), subj, Some(u.clone()))
                }
                Scope::Topic(t) => (
                    c.content.topic(t).map(|x| x.name.clone()).unwrap_or_default(),
                    c.content.subject_of_topic(t).map(|s| s.id.clone()),
                    c.content.unit_of_topic(t).map(|u| u.id.clone()),
                ),
                Scope::Subject(s) => (
                    format!("Quiz misto · {}", c.content.subject(s).map(|x| x.name.clone()).unwrap_or_default()),
                    Some(s.clone()),
                    None,
                ),
                Scope::All => ("Quiz misto".into(), None, None),
            };
            c.start_quiz(SessionKind::Practice, ids, title, subject, unit);
        })
    });
    st.on_start_exam(|sid| {
        with_ctrl(|c| {
            // le stesse scelte della pagina «Simulazioni»: fonti, pesi, domande e tempo
            c.start_sim(&sid, true);
        })
    });
    st.on_start_official(|sid, tag| {
        with_ctrl(|c| {
            // più materie (vuoto: tutte): una dopo l'altra, con il tempo di tutte
            let subjects = c.sim_subjects(&sid);
            let one = !sid.is_empty() && subjects.len() == 1;
            let mut ids: Vec<String> = Vec::new();
            let mut parts = 0u64;
            for s in &subjects {
                let prefix = format!("{s}-{tag}-");
                let mut v: Vec<String> =
                    c.content.questions.iter().filter(|q| q.id.starts_with(&prefix)).map(|q| q.id.clone()).collect();
                v.sort();
                parts += u64::from(!v.is_empty());
                ids.extend(v);
            }
            if !one {
                c.exam_minutes = Some(c.content.syllabus().exam.minutes as u64 * parts.max(1));
            }
            let name = c.content.subject(&sid).map(|s| s.name.clone()).unwrap_or_default();
            let label = c
                .content
                .syllabus()
                .official
                .iter()
                .find(|t| t.tag == tag.as_str())
                .map(|t| t.label.clone())
                .unwrap_or_else(|| tag.to_string());
            let title = if one { format!("{name} · {label}") } else { label };
            let subject = one.then(|| sid.to_string());
            c.start_quiz(SessionKind::Exam, ids, title, subject, None);
        })
    });
    st.on_start_sim(|sid, timed| with_ctrl(|c| c.start_sim(&sid, timed)));
    st.on_sim_src_show(|sid| with_ctrl(|c| c.sim_src_show(&sid)));
    st.on_sim_src_close(|apply| with_ctrl(|c| c.sim_src_close(apply)));
    st.on_sim_toggle_subject(|i| with_ctrl(|c| c.sim_toggle_subject(i.max(0) as usize)));
    st.on_sh_show(|sid| with_ctrl(|c| c.sim_shape_show(&sid)));
    st.on_sh_set(|kind, v| with_ctrl(|c| c.sim_shape_set(kind, v)));
    st.on_sh_set_preset(|p| with_ctrl(|c| c.sim_shape_preset(p)));
    st.on_sh_close(|save| with_ctrl(|c| c.sim_shape_close(save)));
    st.on_sim_w_show(|sid| with_ctrl(|c| c.sim_w_show(&sid)));
    st.on_sim_w_subject(|sid| with_ctrl(|c| c.sim_w_subject(&sid)));
    st.on_sim_w_mode(|m| with_ctrl(|c| c.sim_w_mode(m)));
    st.on_sim_w_step(|u, d| with_ctrl(|c| c.sim_w_step(&u, d)));
    st.on_sim_w_reset(|| with_ctrl(|c| c.sim_w_reset()));
    st.on_sim_w_same(|v| with_ctrl(|c| c.sim_w_same(v)));
    st.on_sim_w_kind(|k| with_ctrl(|c| c.sim_w_kind(k)));
    st.on_sim_w_close(|save| with_ctrl(|c| c.sim_w_close(save)));
    st.on_fs_close(|go| with_ctrl(|c| c.fs_close(go)));
    st.on_fs_toggle(|id| with_ctrl(|c| c.fs_toggle(&id)));
    st.on_fs_set_chip(|i| with_ctrl(|c| c.fs_chip(i)));
    st.on_fs_set_consent(|v| with_ctrl(|c| c.fs_consent(v)));
    st.on_backup_create(|| with_ctrl(|c| c.backup_sheet_open()));
    st.on_backup_restore(|| with_ctrl(|c| c.restore_pick()));
    st.on_sim_src_toggle(|g| with_ctrl(|c| c.sim_src_toggle(&g)));
    st.on_sim_src_set_preset(|p| with_ctrl(|c| c.sim_src_preset(p)));
    st.on_sim_src_set_unseen(|v| with_ctrl(|c| c.sim_src_flags(Some(v), None)));
    st.on_sim_src_set_fill(|v| with_ctrl(|c| c.sim_src_flags(None, Some(v))));
    st.on_start_review(|sid| {
        with_ctrl(|c| {
            let scope = if sid.is_empty() { Scope::All } else { Scope::Subject(sid.to_string()) };
            let ids = select::review(&c.content, &c.history, &scope, REVIEW_N);
            c.start_quiz(SessionKind::Review, ids, "Ripasso insicure e sbagliate".into(), None, None);
        })
    });
    st.on_study_now(|| with_ctrl(|c| c.study_now()));
    st.on_start_cards(|kind, id| with_ctrl(|c| c.start_cards(&kind, &id)));
    st.on_qz_toggle(|kind, id| with_ctrl(|c| c.qz_toggle(&kind, &id)));
    st.on_gp_src_show(|| with_ctrl(|c| c.gp_src_show()));
    st.on_map_sources(|id| with_ctrl(|c| c.map_sources(&id)));
    st.on_set_pause_after_wrong(|v| with_ctrl(|c| c.set_pause_after_wrong(v)));
    st.on_set_sim_instant(|v| with_ctrl(|c| c.set_sim_instant(v)));
    st.on_gp_src_close(|| with_ctrl(|c| c.gp_src_close()));
    st.on_gp_src_set_preset(|p| with_ctrl(|c| c.gp_src_preset(p)));
    st.on_gp_src_set_n(|n| with_ctrl(|c| c.gp_src_set_n(n)));
    st.on_gh_toggle(|on| with_ctrl(|c| c.gh_toggle(on)));
    st.on_adopt_legacy_id(|| with_ctrl(|c| c.adopt_legacy_id()));
    st.on_gh_load_branches(|| with_ctrl(|c| c.gh_load_branches()));
    st.on_gh_pick_branch(|b| with_ctrl(|c| c.gh_pick_branch(&b)));
    st.on_gh_add_exam(|b| with_ctrl(|c| c.gh_add_exam(&b)));
    st.on_qz_set_n(|n| with_ctrl(|c| c.qz_toggle("n", &n.to_string())));
    st.on_qz_start(|| with_ctrl(|c| c.qz_start()));
    st.on_select_option(|k| with_ctrl(|c| c.select_option(k)));
    st.on_fill_edited(|t| with_ctrl(|c| c.fill_edited(t.to_string())));
    st.on_toggle_unsure(|| with_ctrl(|c| c.toggle_unsure()));
    st.on_confirm(|| with_ctrl(|c| c.confirm()));
    st.on_dont_know(|| with_ctrl(|c| c.dont_know()));
    st.on_goals_realign(|| with_ctrl(|c| c.goals_realign()));
    st.on_set_why(|k| with_ctrl(|c| c.set_why(k)));
    st.on_next(|| with_ctrl(|c| c.next()));
    st.on_skip(|| with_ctrl(|c| c.skip()));
    st.on_prev(|| with_ctrl(|c| c.prev()));
    st.on_goto(|k| with_ctrl(|c| c.goto(k.max(0) as usize)));
    st.on_finish(|| with_ctrl(|c| c.request_finish()));
    st.on_result_toggle_flag(|k| with_ctrl(|c| c.result_toggle_flag(k.max(0) as usize)));
    st.on_results_close(|| with_ctrl(|c| c.results_close()));
    st.on_results_drill(|| with_ctrl(|c| c.results_drill()));
    st.on_results_more(|| with_ctrl(|c| c.results_more()));
    st.on_nd_set_level(|k| with_ctrl(|c| c.nd_set_level(k)));
    st.on_nd_toggle(|i, on| with_ctrl(|c| c.nd_toggle(i, on)));
    st.on_nd_toll_toggle(|i| with_ctrl(|c| c.nd_toll_toggle(i)));
    st.on_nd_rest_toggle(|i| with_ctrl(|c| c.nd_rest_toggle(i)));
    st.on_nd_evening_set(|t| with_ctrl(|c| c.nd_evening_set(&t)));
    st.on_card_flip(|| with_ctrl(|c| c.card_flip()));
    st.on_card_grade(|g| with_ctrl(|c| c.card_grade(g)));
    st.on_term_toggle(|| with_ctrl(|c| c.term_toggle()));
    st.on_card_toggle_unsure(|| with_ctrl(|c| c.card_toggle_unsure()));
    st.on_flag_toggle(|id| with_ctrl(|c| c.toggle_flag(&id, true)));
    st.on_side_study_open(|| with_ctrl(|c| c.side_study_open()));
    st.on_goals_play(|t, review| with_ctrl(|c| c.goals_play(t.to_string(), review)));
    st.on_gp_read(|i| with_ctrl(|c| c.gp_read(i)));
    st.on_goals_set_view(|v| with_ctrl(|c| c.plan_view(v)));
    st.on_pl_apply(|| with_ctrl(|c| c.plan_apply()));
    st.on_pl_other(|| with_ctrl(|c| c.plan_other()));
    st.on_pl_discard(|| with_ctrl(|c| c.plan_discard()));
    st.on_pl_shift(|d| with_ctrl(|c| c.plan_shift(d)));
    st.on_pl_open_day(|k| with_ctrl(|c| c.plan_open_day(&k)));
    st.on_pl_close_day(|| with_ctrl(|c| c.plan_close_day()));
    st.on_pl_move(|i, k| with_ctrl(|c| c.plan_move(i, &k)));
    st.on_pl_remove(|i| with_ctrl(|c| c.plan_remove(i)));
    st.on_pl_add(|t| with_ctrl(|c| c.plan_add(&t)));
    st.on_pl_time(|| with_ctrl(|c| c.plan_time_open()));
    st.on_pl_min(|i, d| with_ctrl(|c| c.plan_min(i, d)));
    st.on_pl_set_auto(|on| with_ctrl(|c| c.plan_set_auto(on)));
    st.on_pl_sim(|d| with_ctrl(|c| c.plan_sim(d)));
    st.on_pl_recalc(|| with_ctrl(|c| c.plan_recalc()));
    // quiz appena aperto: nel riquadro accanto gli strumenti della materia (uno solo: subito quello)
    st.on_gp_quiz_tools(|| {
        with_ctrl(|c| {
            c.side_study_open();
            let tools = c.ui().global::<AppState>().get_side_tools();
            if tools.row_count() == 1 {
                if let Some(t) = tools.row_data(0) {
                    c.open_tool(&t.id);
                }
            }
        })
    });
    st.on_group_request(|pk, accept| with_ctrl(|c| c.group_request_decide(&pk, accept)));
    st.on_group_close(|| with_ctrl(|c| c.group_close()));
    st.on_open_ref_quiz(|| {
        with_ctrl(|c| {
            let r = c.current_question_ref();
            c.open_ref(r);
        })
    });
    st.on_open_ref_result(|k| {
        with_ctrl(|c| {
            let r = c
                .results
                .as_ref()
                .and_then(|s| s.items.get(k.max(0) as usize))
                .and_then(|it| c.content.question(&it.id))
                .and_then(|q| c.content.resolve_ref(q.book_ref.as_ref(), &q.topic));
            c.open_ref(r);
        })
    });
    st.on_open_ref_card(|| {
        with_ctrl(|c| {
            let r = c
                .cards
                .as_ref()
                .and_then(|r| r.queue.get(r.idx))
                .and_then(|id| c.content.card(id))
                .and_then(|card| c.content.resolve_ref(card.book_ref.as_ref(), &card.topic));
            c.open_ref(r);
        })
    });
    st.on_open_book(|id| with_ctrl(|c| c.open_book(&id)));
    st.on_unit_read(|| with_ctrl(|c| c.unit_read()));
    st.on_unit_formulario(|| with_ctrl(|c| c.unit_formulario()));
    st.on_quiz_formulario(|| with_ctrl(|c| c.quiz_formulario()));
    st.on_gp_formulario(|| {
        with_ctrl(|c| {
            let ui = c.ui();
            let st = ui.global::<AppState>();
            st.set_gp_open(false);
            let t = st.get_gp_topic().to_string();
            c.open_formulario(&t);
        })
    });
    st.on_open_tool(|id| with_ctrl(|c| c.open_tool(&id)));
    st.on_tl_select(|i| with_ctrl(|c| c.tl_select(i)));
    st.on_tl_quiz(|| with_ctrl(|c| c.tl_quiz()));
    st.on_tl_book(|| with_ctrl(|c| c.tl_book()));
    st.on_tl_search(|q| with_ctrl(|c| c.tl_search(&q)));
    st.on_tl_input(|i, t| with_ctrl(|c| c.tl_input(i, &t)));
    st.on_tl_reset(|| with_ctrl(|c| c.tl_reset()));
    st.on_ct_tool_menu(|id| with_ctrl(|c| c.ct_tool_menu(&id)));
    st.on_ct_tool_add(|pkg, id| with_ctrl(|c| c.ct_tool_add(&pkg, &id)));
    st.on_ct_tool_share(|| with_ctrl(|c| c.ct_tool_share()));
    st.on_ct_tool_remove(|| with_ctrl(|c| c.ct_tool_remove()));
    st.on_ct_tool_copy(|id| with_ctrl(|c| c.ct_tool_copy(&id)));
    st.on_ct_tools_add_open(|| with_ctrl(|c| c.ct_tools_add_open()));
    st.on_open_subject_link(|i| {
        with_ctrl(|c| {
            let cur = c.ui().global::<AppState>().get_current_subject().to_string();
            let link = c
                .content
                .subject(&cur)
                .and_then(|s| s.links.get(i as usize))
                .and_then(|l| c.content.resolve_ref(Some(&l.at), ""));
            c.open_ref(link)
        })
    });
    st.on_send_session_feedback(|| with_ctrl(|c| c.send_session_feedback()));
    st.on_send_feedback(|| {
        with_ctrl(|c| {
            let back_to_results = c.results.is_some() && c.fb_item.is_some();
            c.send_feedback();
            if back_to_results {
                c.set_page(P_RESULTS);
            }
        })
    });
    st.on_report_result(|k| with_ctrl(|c| c.report_result(k.max(0) as usize)));
    st.on_contest_result(|k| with_ctrl(|c| c.contest_result_ask(k.max(0) as usize)));
    st.on_contest_quiz(|| with_ctrl(|c| c.contest_quiz_toggle()));
    st.on_clear_fb_item(|| {
        with_ctrl(|c| {
            c.fb_item = None;
            let ui = c.ui();
            let st = ui.global::<AppState>();
            st.set_fb_item(ss(""));
            st.set_fb_item_text(ss(""));
        })
    });
    st.on_reader_prev(|| {
        with_ctrl(|c| {
            let k = c.reader.as_ref().map(|r| r.pos.saturating_sub(1)).unwrap_or(0);
            c.reader_goto(k);
        })
    });
    st.on_reader_next(|| {
        with_ctrl(|c| {
            let k = c.reader.as_ref().map(|r| r.pos + 1).unwrap_or(0);
            c.reader_goto(k);
        })
    });
    st.on_reader_goto(|k| with_ctrl(|c| c.reader_goto(k.max(0) as usize)));
    st.on_sync_now(|| with_ctrl(|c| c.start_sync(true)));
    st.on_nd_at_set(|t| with_ctrl(|c| c.nd_at_set(&t)));
    st.on_nd_dates_set(|on| with_ctrl(|c| c.nd_dates_set(on)));
    st.on_nd_plan_set(|on| with_ctrl(|c| c.nd_plan_set(on)));
    st.on_nd_ask_pick(|k| with_ctrl(|c| c.nd_ask_pick(k)));
    st.on_goals_toggle(|i| with_ctrl(|c| c.goals_toggle(i)));
    st.on_goals_add(|t| with_ctrl(|c| c.goals_add(t.to_string())));
    st.on_goals_remove(|i| with_ctrl(|c| c.goals_remove(i)));
    st.on_goals_pick_subject(|id| {
        with_ctrl(|c| {
            c.ui().global::<AppState>().set_goal_subject(id);
            c.refresh_goal_topics();
        })
    });
    st.on_open_settings(|| {
        with_ctrl(|c| {
            c.setting_back = None;
            c.refresh_settings_info();
            c.set_page(P_SETTINGS);
        })
    });
    st.on_open_feedback(|| {
        with_ctrl(|c| {
            c.feedback_from_settings = true;
            c.refresh_feedback();
            c.set_page(P_FEEDBACK);
        })
    });
    st.on_goals_confirm(|| with_ctrl(|c| c.goals_confirm()));
    st.on_goals_search(|q| with_ctrl(|c| c.goals_search(&q)));
    st.on_goals_edit(|| with_ctrl(|c| c.goals_edit()));
    let weak = ui.as_weak();
    st.on_goals_train(move |t| {
        if let Some(u) = weak.upgrade() {
            u.global::<AppState>().invoke_start_practice("topic".into(), t);
        }
    });
    st.on_goals_study(|t| {
        with_ctrl(|c| {
            let r = c.content.resolve_ref(None, &t);
            if r.is_none() {
                c.toast("Nessun materiale di studio collegato a questo argomento");
            }
            c.open_ref(r);
        })
    });
    st.on_goals_review(|t| {
        with_ctrl(|c| {
            let topic = t.to_string();
            let mastery = c
                .progress
                .subjects
                .iter()
                .flat_map(|s| &s.units)
                .flat_map(|u| &u.topics)
                .find(|x| x.id == topic)
                .map(|x| x.mastery)
                .unwrap_or(0.0);
            let n = if mastery < 0.5 { 10 } else { 6 };
            let ids = select::spaced(&c.content, &c.history, &topic, n);
            let name = c.content.topic(&topic).map(|x| x.name.clone()).unwrap_or_default();
            let subject = c.content.subject_of_topic(&topic).map(|s| s.id.clone());
            let unit = c.content.unit_of_topic(&topic).map(|u| u.id.clone());
            c.start_quiz(SessionKind::Practice, ids, format!("Ripasso · {name}"), subject, unit);
        })
    });
    st.on_save_settings(|| with_ctrl(|c| c.save_settings()));
    st.on_import_pack(|| with_ctrl(|c| c.pick_pack()));
    st.on_open_contents(|| with_ctrl(|c| c.open_contents()));
    st.on_contents_show_more(|| with_ctrl(|c| c.contents_show_more()));
    st.on_open_guide(|| with_ctrl(|c| c.open_guide()));
    st.on_crop_done(|x, y, s| with_ctrl(|c| c.crop_done(x, y, s)));
    st.on_crop_cancel(|| with_ctrl(|c| c.crop_cancel()));
    st.on_focus_search(|q| with_ctrl(|c| c.focus_search(&q)));
    st.on_open_pdf_tools(|| with_ctrl(|c| c.open_pdf_tools()));
    st.on_open_creator(|new| with_ctrl(|c| c.open_creator(new)));
    st.on_ag_edit(|id| with_ctrl(|c| c.ag_open(&id)));
    st.on_ag_close(|| with_ctrl(|c| c.ag_close()));
    st.on_ag_save(|start| with_ctrl(|c| c.ag_save(start)));
    st.on_ag_delete(|| with_ctrl(|c| c.ag_delete()));
    st.on_ag_color_pick(|i| with_ctrl(|c| c.ag_color_pick(i)));
    st.on_ag_show_set(|v| with_ctrl(|c| c.ag_show_set(v)));
    st.on_ag_call(|id| with_ctrl(|c| c.ag_call(&id)));
    st.on_ag_call_end(|w| with_ctrl(|c| c.ag_call_end(w)));
    st.on_ag_month_by(|d| with_ctrl(|c| c.ag_month(d)));
    st.on_ag_pick(|k| with_ctrl(|c| c.ag_pick(&k)));
    st.on_ag_kind_set(|k| with_ctrl(|c| c.ag_kind(k)));
    st.on_ag_link(|p| with_ctrl(|c| c.ag_link(&p)));
    st.on_ag_quick_exam(|id| with_ctrl(|c| c.ag_quick_exam(&id)));
    st.on_ag_field_set(|i| with_ctrl(|c| c.ag_field(i)));
    st.on_cal_open(|| with_ctrl(|c| c.cal_open()));
    st.on_cal_month_by(|d| with_ctrl(|c| c.cal_month(d)));
    st.on_cal_day(|k| with_ctrl(|c| c.cal_pick(&k)));
    st.on_cal_add(|| with_ctrl(|c| c.cal_add()));
    st.on_cal_call(|e, id| with_ctrl(|c| c.ag_quick(&e, &id, None)));
    st.on_cal_move_open(|e| with_ctrl(|c| c.cal_move_open(&e)));
    st.on_cal_mv_pick(|i| with_ctrl(|c| c.cal_move_pick(i)));
    st.on_cal_mv_to(|k| with_ctrl(|c| c.cal_move_to(&k)));
    st.on_cal_mv_end(|half| with_ctrl(|c| c.cal_move_go(half)));
    st.on_cal_keep(|| with_ctrl(|c| c.cal_keep()));
    st.on_cal_time(|| with_ctrl(|c| c.cal_time_open()));
    st.on_cal_min(|i, d| with_ctrl(|c| c.cal_min(i, d)));
    st.on_cal_auto(|on| with_ctrl(|c| c.cal_auto(on)));
    st.on_ag_play(|id| with_ctrl(|c| c.subject_play(&id)));
    st.on_ag_choose(|id, whole| with_ctrl(|c| c.set_subject(&id, whole)));
    st.on_open_simlog(|| with_ctrl(|c| c.open_simlog()));
    st.on_notify(|m| with_ctrl(|c| c.toast(m.to_string())));
    st.on_simlog_open(|id| with_ctrl(|c| c.simlog_open(&id)));
    st.on_cr_create_exam(|n| with_ctrl(|c| c.creator_new_exam(&n)));
    st.on_cr_open_file(|k, p| with_ctrl(|c| c.creator_open_file(k, &p)));
    st.on_cr_refresh_prompt(|| with_ctrl(|c| c.creator_prompt()));
    st.on_cr_save(|| with_ctrl(|c| c.creator_save()));
    st.on_cr_open_figure(|p| with_ctrl(|c| c.creator_open_figure(&p)));
    st.on_cr_close(|| with_ctrl(|c| c.creator_close()));
    st.on_update_install(|| with_ctrl(|c| c.updates_install()));
    // build privata: si aggiorna dalle release del proprio repository GitHub (vedi github.rs)
    st.on_update_check(|| with_ctrl(|c| c.updates_check_now()));
    st.set_update_can_check(
        updates::enabled() || cfg!(target_os = "android") || std::env::var_os("FLATPAK_ID").is_some(),
    );
    st.on_news_all(|| with_ctrl(|c| c.news_all()));
    st.on_pdf_split(|| with_ctrl(|c| c.pdf_pick(pdftools::PdfTool::Split)));
    st.on_pdf_text(|| with_ctrl(|c| c.pdf_pick(pdftools::PdfTool::Text)));
    st.on_pdf_ocr(|| with_ctrl(|c| c.pdf_pick(pdftools::PdfTool::Ocr)));
    st.on_pdf_stop(|| with_ctrl(|c| c.ocr_stop.store(true, std::sync::atomic::Ordering::SeqCst)));
    st.set_ocr_available(cfg!(not(target_arch = "wasm32")));
    st.on_open_profile(|id| with_ctrl(|c| c.profile_open(&id)));
    st.on_pf_size(|| with_ctrl(|c| c.posa_draw(false)));
    st.on_pf_tick(|| with_ctrl(|c| c.posa_tick()));
    st.on_pf_turn(|dx, dy| with_ctrl(|c| c.posa_turn(dx, dy)));
    st.on_pf_tap(|x, y| with_ctrl(|c| c.posa_tap(x, y)));
    st.on_pf_mode(|corre| with_ctrl(|c| c.posa_mode(corre)));
    st.on_heat_shift(|which, d| {
        with_ctrl(|c| {
            if let Some(b) = c.heat_back.get_mut(which as usize) {
                *b = (*b + d).max(0);
            }
            c.refresh_group();
        })
    });
    // «Segui»: la telecamera segue la monoposto sul circuito (finché è in
    // pista, o fino a «Tutto il circuito» o alla ✕ dell'etichetta)
    st.on_car_follow(|id| {
        with_ctrl(|c| {
            if !id.is_empty() && c.cam_other.as_deref() == Some(id.as_str()) {
                c.cam_unfollow();
                return;
            }
            // vuoto: la propria, o un altro a caso se non si è in pista
            c.cam_follow = (!id.is_empty()).then(|| id.to_string());
            c.cam_other = None;
            c.px_fallback = false;
            c.race_view = None;
            c.refresh_group();
        })
    });
    st.on_car_unfollow(|| with_ctrl(|c| c.cam_unfollow()));
    st.on_cal_pick(|i| {
        with_ctrl(|c| {
            let ids = c.ui().global::<AppState>().get_cal_ids();
            c.cal_sel = slint::Model::row_data(&ids, i as usize).map(|s| s.to_string()).unwrap_or_default();
            c.refresh_group();
        })
    });
    st.on_show_in_circuit(|id| {
        with_ctrl(|c| {
            c.profile_sel = None;
            c.race_view = None;
            c.cam_follow = Some(id.to_string());
            c.refresh_group();
        })
    });
    st.on_gcal_mode(|month| {
        with_ctrl(|c| {
            c.gcal_month = month;
            c.gcal_off = 0;
            c.refresh_group();
        })
    });
    st.on_gcal_shift(|d| {
        with_ctrl(|c| {
            c.gcal_off = (c.gcal_off - d).max(0);
            c.refresh_group();
        })
    });
    st.on_gcal_select(|i| {
        with_ctrl(|c| {
            c.gcal_sel = if i < 0 || c.gcal_sel == Some(i as i64) { None } else { Some(i as i64) };
            c.refresh_group();
        })
    });
    st.set_guide_llm(ss(books::guide_for_llm()));
    st.on_rd_copied(|| with_ctrl(|c| c.toast("Copiato")));
    st.on_rd_share(|t| {
        with_ctrl(|c| {
            if !crate::share_text(&t) {
                c.toast("Condivisione non disponibile qui: usa «Copia»");
            }
        })
    });
    st.on_contents_add(|| with_ctrl(|c| c.contents_add()));
    st.on_contents_remove(|p| with_ctrl(|c| c.contents_remove_ask(&p)));
    st.on_contents_filter(|k| with_ctrl(|c| c.contents_filter(k)));
    st.on_contents_toggle(|p| with_ctrl(|c| c.contents_toggle(&p)));
    st.on_contents_remove_selected(|| with_ctrl(|c| c.contents_remove_selected()));
    st.on_contents_clear_sel(|| with_ctrl(|c| c.contents_clear_sel()));
    st.on_contents_export(|| with_ctrl(|c| c.contents_export()));
    st.on_contents_check(|| with_ctrl(|c| c.contents_check()));
    st.on_select_exam(|id| with_ctrl(|c| c.open_exam(&id)));
    st.on_remove_exam(|id| with_ctrl(|c| c.remove_exam(&id)));
    st.on_save_username(|n| with_ctrl(|c| c.save_username(&n)));
    st.on_legal_accept(|| with_ctrl(|c| c.legal_accept()));
    st.on_car_color(|v| with_ctrl(|c| c.set_car_color(v as u32)));
    st.on_px_ping(|w, h, f| with_ctrl(|c| c.px_ping(w, h, f)));
    st.on_px_map_ping(|th, u0, v0, u1, v1| with_ctrl(|c| c.map_ping(th, u0, v0, u1, v1)));
    st.on_car_skin(|id| with_ctrl(|c| c.set_car_skin(&id)));
    st.on_lk_open(|| with_ctrl(|c| c.locker_open()));
    st.on_lk_turn(|dx, dy| with_ctrl(|c| c.locker_turn(dx, dy)));
    st.on_lk_tick(|| with_ctrl(|c| c.locker_tick()));
    st.on_lk_mode(|p, corre| with_ctrl(|c| c.locker_mode(p, corre)));
    st.on_lk_slot_set(|p| with_ctrl(|c| c.locker_slot(p)));
    st.on_lk_wear(|i| with_ctrl(|c| c.locker_wear(i)));
    st.on_lk_strip(|| with_ctrl(|c| c.locker_strip()));
    st.on_theme_color(|v| with_ctrl(|c| c.set_theme_color(v as u32)));
    st.on_theme_set_mode(|v| with_ctrl(|c| c.set_theme_mode(v)));
    st.on_system_bars(crate::light_bars);
    st.on_reduce_motion_set(|v| with_ctrl(|c| c.set_reduce_motion(v)));
    st.on_focus_extend(|m| with_ctrl(|c| c.focus_extend(m as i64)));
    st.on_focus_break(|| with_ctrl(|c| c.focus_break_ask()));
    st.on_group_set_circuit(|i| with_ctrl(|c| c.group_set_circuit(i)));
    st.on_sday_non_posso(|v| with_ctrl(|c| c.sday_non_posso(v)));
    st.on_sday_accendi(|v| with_ctrl(|c| c.sday_accendi(v)));
    st.on_sday_apri_scelta(|| with_ctrl(|c| c.sday_apri_scelta()));
    st.on_sday_scrivi(|k, t| with_ctrl(|c| c.sday_scrivi(k, &t)));
    st.on_sday_prendi(|i| with_ctrl(|c| c.sday_prendi(i)));
    st.on_sday_prepara(|| with_ctrl(|c| c.sday_prepara()));
    st.on_sday_conferma(|| with_ctrl(|c| c.sday_conferma()));
    st.on_sday_chiudi(|| with_ctrl(|c| c.sday_chiudi()));
    st.on_sday_quando(|| with_ctrl(|c| c.sday_apri_presenze()));
    st.on_sday_tocca(|i| with_ctrl(|c| c.sday_tocca(i)));
    st.on_sday_recupera(|| with_ctrl(|c| c.sday_chiedi_recupero()));
    st.on_race_view_toggle(|| with_ctrl(|c| c.race_view_toggle()));
    st.set_circuit_names(model(
        (0..prep_core::group::circuits()).map(|i| ss(prep_core::group::circuit_name(i))).collect::<Vec<_>>(),
    ));
    st.on_gh_new_branch(|n| with_ctrl(|c| c.gh_new_branch(&n)));
    st.on_gh_save_branch(|n| with_ctrl(|c| c.gh_save_branch(&n)));
    st.on_offer_branch_save(|n| with_ctrl(|c| c.offer_branch_save(&n)));
    st.on_open_goals(|| {
        with_ctrl(|c| {
            c.set_page(P_GOALS);
            let v = c.ui().global::<AppState>().get_goals_view();
            if v > 0 {
                c.plan_view(v);
            }
        })
    });
    st.on_bt_listen(|| crate::bt_cmd("btListen", None));
    st.on_bt_scan(|| {
        with_ctrl(|c| {
            c.bt.found.clear();
            c.refresh_bt();
        });
        crate::bt_cmd("btScan", None)
    });
    st.on_bt_connect(|addr| crate::bt_cmd("btConnect", Some(&addr)));
    st.on_bt_close(|| {
        crate::bt_cmd("btClose", None);
        with_ctrl(|c| {
            c.bt.connected = None;
            c.bt.status = String::new();
            c.refresh_bt();
        })
    });
    st.on_group_create(|n| with_ctrl(|c| c.group_create(&n)));
    st.on_group_join(|t| with_ctrl(|c| c.group_join(&t)));
    st.on_group_select(|code| with_ctrl(|c| c.group_select(&code)));
    st.on_group_leave(|code| with_ctrl(|c| c.group_leave(&code)));
    st.on_group_invite(|| with_ctrl(|c| c.group_invite()));
    st.on_group_code_copied(|| with_ctrl(|c| c.toast("Codice copiato")));
    st.on_pick_photo(|k| with_ctrl(|c| c.pick_photo(&k)));
    st.on_remove_photo(|k| with_ctrl(|c| c.remove_photo(&k)));
    st.on_group_kick(|u| with_ctrl(|c| c.group_kick(&u)));
    st.on_group_rename(|n| with_ctrl(|c| c.group_rename(&n)));
    st.on_focus_setup(|o| with_ctrl(|c| c.focus_setup(o)));
    st.on_focus_prepare(|| with_ctrl(|c| c.focus_prepare()));
    st.on_focus_toggle(|p| with_ctrl(|c| c.focus_toggle(&p)));
    st.on_focus_set_minutes(|m| with_ctrl(|c| c.focus_set_minutes(m)));
    st.on_focus_start(|| {
        with_ctrl(|c| {
            c.focus_join_until = None;
            c.focus_start()
        })
    });
    st.on_focus_join(|| with_ctrl(|c| c.focus_join()));
    st.on_focus_set_pit_free(|v| with_ctrl(|c| c.focus_set_pit_free(v)));
    st.on_focus_set_dnd(|v| with_ctrl(|c| c.focus_set_dnd(v)));
    st.on_focus_perm(|k| crate::focus::permission(&k));
    st.on_focus_launch(|p| crate::focus::launch(&p));
    st.on_focus_dial(crate::focus::dial);
    st.on_group_ping(|u| with_ctrl(|c| c.group_ping(&u)));
    st.on_study_start(|| {
        with_ctrl(|c| {
            c.px_go = Some(Instant::now());
            c.study_set(prep_core::group::State::Studying)
        })
    });
    st.on_study_pause(|| with_ctrl(|c| c.study_set(prep_core::group::State::Pause)));
    st.on_study_stop(|| with_ctrl(|c| c.study_set(prep_core::group::State::Idle)));
    st.on_group_set_period(|p| {
        with_ctrl(|c| {
            c.group_period = match p {
                1 => prep_core::group::Period::Week,
                2 => prep_core::group::Period::Month,
                3 => prep_core::group::Period::Total,
                _ => prep_core::group::Period::Today,
            };
            c.refresh_group();
        })
    });
    st.on_p2p_connect(|| with_ctrl(|c| c.p2p_connect()));
    st.on_p2p_disconnect(|| with_ctrl(|c| c.p2p_disconnect()));
    st.on_relay_sync(|| with_ctrl(|c| c.sync_now()));
    st.on_vf_action(|a| with_ctrl(|c| c.via_file_action(a)));
    st.on_group_diag_open(|| with_ctrl(|c| c.group_diag_open()));
    st.on_group_diag_close(|| with_ctrl(|c| c.ui().global::<AppState>().set_gd_open(false)));
    st.on_group_repair_ask(|| with_ctrl(|c| c.group_repair_ask()));
    st.on_group_repair(|go| with_ctrl(|c| c.group_repair(go)));
    st.on_group_diag_copied(|| with_ctrl(|c| c.toast("Diagnostica copiata")));
    st.on_p2p_download(|peer, exam| with_ctrl(|c| c.p2p_download(Sess::Sync, &peer, &exam)));
    st.on_share_start(|| with_ctrl(|c| c.share_start()));
    st.on_share_join(|| with_ctrl(|c| c.share_join()));
    st.on_share_stop(|| with_ctrl(|c| c.close_session(Sess::Share)));
    st.on_share_download(|peer, exam| with_ctrl(|c| c.p2p_download(Sess::Share, &peer, &exam)));
    st.on_wave_path(|x0, x1, cy, amp, wl, phase| ss(wave_path(x0, x1, cy, amp, wl, phase)));
    st.on_dialog_ok(|| with_ctrl(|c| c.dialog_ok()));
    st.on_dialog_alt_clicked(|| with_ctrl(|c| c.dialog_alt()));
    st.on_pause_quiz(|| with_ctrl(|c| c.pause_quiz()));
    st.on_resume_quiz(|| with_ctrl(|c| c.resume_quiz()));
    st.on_app_hidden(|| with_ctrl(|c| c.app_hidden()));
    st.on_discard_paused(|| with_ctrl(|c| c.discard_paused()));
    st.on_dialog_cancel(|| with_ctrl(|c| c.close_dialog()));
    st.on_pod_continue(|| with_ctrl(|c| c.podium_next()));
    st.on_day_close(|| with_ctrl(|c| c.podium_next()));
    st.on_day_tap(|| with_ctrl(|c| c.podium_open_day()));

    // promemoria desktop: processo in background (e via l'avvio automatico delle versioni vecchie)
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    crate::desktop_reminder::start();
    // sync all'avvio
    ctrl.borrow_mut().start_sync(false);

    // errore nella sessione precedente: proposta di segnalazione, a interfaccia pronta
    slint::Timer::single_shot(Duration::from_millis(1200), || with_ctrl(|c| c.crash_check()));
    // novità dell'aggiornamento appena installato
    slint::Timer::single_shot(Duration::from_millis(900), || {
        with_ctrl(|c| {
            // in fila: aggiornamento obbligatorio, premiazioni (mese, settimana, ieri), poi note
            // legali e novità
            c.podium_check();
            c.intro_next();
        })
    });
    // l'elenco delle app per la concentrazione si prepara subito, in background: così
    // «Scegli durata e app» si apre senza attese
    slint::Timer::single_shot(Duration::from_millis(2500), || {
        with_ctrl(|c| {
            if crate::focus::available() {
                c.load_focus_apps();
            }
        })
    });

    ui.invoke_sync_bars();
    crate::demo::maybe_run(&ui);
    let r = ui.run();
    with_ctrl(|c| {
        c.autosave_quiz();
        c.flush_flags();
        c.save_cards();
        // finestra chiusa: si chiude tutto, anche il promemoria in background
        #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
        crate::desktop_reminder::stop_daemon(&c.store.base);
    });
    r
}

/// Classifica il tono della snackbar: `0` info, `1` successo, `2` avviso, `3` errore, `4` sync.
fn classify_toast_kind(msg: &str) -> i32 {
    let m = msg.to_lowercase();
    const ERR: &[&str] = &[
        "errore",
        "non riuscit",
        "non riesco",
        "non leggibile",
        "non valid",
        "non creat",
        "non salvat",
        "non importat",
        "non aggiunt",
        "non ripristinat",
        "non ripristinabil",
        "non copiat",
        "non ricevut",
        "non apribil",
        "non tolt",
        "non disponibile",
        "non trov",
        "fallit",
        "impossibile",
        "nessun relay",
        "manca spazio",
    ];
    if ERR.iter().any(|k| m.contains(k)) {
        return 3;
    }
    const WARN: &[&str] = &[
        "interrotta",
        "rimasta aperta",
        "già aperta",
        "già finita",
        "non è più",
        "scadut",
        "almeno ",
        "prima ",
        "scrivi ",
        "nessun ",
        "nessuna ",
        "senza ",
    ];
    if WARN.iter().any(|k| m.contains(k)) {
        return 2;
    }
    const OK: &[&str] = &[
        "sincronizzato",
        "aggiunt",
        "salvat",
        "creat",
        "copiat",
        "eliminat",
        "ripristinat",
        "esportat",
        "importat",
        "collegat",
        "accettat",
        "avviat",
        "allungat",
        "terminat",
        "contati una volta",
        "aggiornat",
        "pront",
    ];
    if OK.iter().any(|k| m.contains(k)) {
        return 1;
    }
    const SYNC: &[&str] = &["sincronizz", "riprovo", "scarico"];
    if SYNC.iter().any(|k| m.starts_with(k)) {
        return 4;
    }
    0
}

#[cfg(test)]
mod toast_tests {
    use super::{classify_toast_kind, resolve_practice_n};

    #[test]
    fn resolve_practice_n_clamps_and_defaults() {
        assert_eq!(resolve_practice_n(0), 20);
        assert_eq!(resolve_practice_n(15), 15);
        assert_eq!(resolve_practice_n(500), 200);
    }

    #[test]
    fn classifies_real_app_toasts() {
        assert_eq!(classify_toast_kind("Errore: disco pieno"), 3);
        assert_eq!(classify_toast_kind("Salvataggio non riuscito"), 3);
        assert_eq!(classify_toast_kind("Pacchetto non importato: file corrotto"), 3);
        assert_eq!(classify_toast_kind("File non aggiunto: permesso negato"), 3);
        assert_eq!(classify_toast_kind("Quiz non salvato"), 3);
        assert_eq!(classify_toast_kind("Preferenze non ripristinate: formato ignoto"), 3);
        assert_eq!(classify_toast_kind("Strumento non copiato: disco pieno"), 3);
        assert_eq!(classify_toast_kind("Esame non ricevuto"), 3);
        assert_eq!(classify_toast_kind("Backup non ripristinabile"), 3);
        assert_eq!(classify_toast_kind("Non riesco ad aprire il browser"), 3);
        assert_eq!(classify_toast_kind("Gruppo riparato: chi manca comparirà tra le richieste"), 0);
        assert_eq!(classify_toast_kind("Sessione rimasta aperta troppo a lungo"), 2);
        assert_eq!(classify_toast_kind("Password di almeno 8 caratteri"), 2);
        assert_eq!(classify_toast_kind("Concentrazione allungata"), 1);
        assert_eq!(classify_toast_kind("Due dispositivi insieme: 2 min 56 s contati una volta sola"), 1);
        assert_eq!(classify_toast_kind("Sincronizzazione in corso…"), 4);
        assert_eq!(classify_toast_kind("Scarico l'esame dal ramo «main»…"), 4);
        assert_eq!(classify_toast_kind("Prossima apertura"), 0);
    }
}
