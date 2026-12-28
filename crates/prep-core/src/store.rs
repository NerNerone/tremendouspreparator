//! Archivio locale nella cartella dati privata dell'app.
//!
//! Le impostazioni sono comuni a tutta l'app (`<base>/settings.json`); il resto è per esame,
//! in `<base>/exams/<id>/` (vedi [`crate::exams`]):
//!
//! ```text
//! <base>/settings.json          nome utente, token e repository, promemoria
//! <root>/mirror/<percorso repo> copia locale di content/** e progress/**
//! <root>/mirror_index.json      sha git di ogni file del mirror
//! <root>/outbox/<id>.json       commit in attesa di invio (offline)
//! <root>/sync_state.json        esito dell'ultima sincronizzazione
//! ```

use crate::feedback::{Feedback, FeedbackStatus};
use crate::github::git_blob_sha;

/// Impronta di un file come blob git (nome usato dal codice in comune con la build pubblica).
pub fn blob_sha(bytes: &[u8]) -> String {
    git_blob_sha(bytes)
}
use crate::progress::Assessment;
use crate::session::Session;
use crate::vfs as fs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "d_api")]
    pub api_base: String,
    #[serde(default = "d_owner")]
    pub owner: String,
    #[serde(default = "d_repo")]
    pub repo: String,
    /// vuoto = branch predefinito del repository
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub token: String,
    /// sincronizzazione con un repository GitHub (spenta finché non la si accende in Opzioni)
    #[serde(default)]
    pub github_on: bool,
    /// notifica giornaliera di ripasso
    #[serde(default = "d_true")]
    pub reminder_enabled: bool,
    /// orario della notifica, "HH:MM" (ora locale)
    #[serde(default = "d_rem_time")]
    pub reminder_time: String,
    /// promemoria di fine giornata sugli obiettivi non completati, "HH:MM"
    #[serde(default = "d_eve_time")]
    pub evening_time: String,
    /// orari dei promemoria del giorno (mattina, dopo pranzo, pomeriggio, sera)
    #[serde(default = "d_times")]
    pub reminder_times: Vec<String>,
    /// orari tra `reminder_times` spenti uno per uno (la fascia resta, senza notifica)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminder_off: Vec<String>,
    /// nome con cui ci si presenta agli altri dispositivi (sincronizzazione, studio di gruppo)
    #[serde(default)]
    pub username: String,
    /// identificativo casuale di questo dispositivo (sincronizzazione tra dispositivi)
    #[serde(default)]
    pub device_id: String,
    /// collegarsi da soli all'avvio; la chiave di stanza derivata resta salvata solo in questo caso
    #[serde(default = "d_true")]
    pub p2p_auto: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub p2p_password: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub p2p_room_key: String,
    /// relay Nostr da usare; vuoto = quelli predefiniti
    #[serde(default)]
    pub relays: Vec<String>,
    /// sincronizzazione e condivisione solo con collegamento diretto (niente dati attraverso i relay)
    #[serde(default)]
    pub direct_only: bool,
    /// segreto di questo dispositivo (mai spedito) da cui si ricava la firma fissa delle sue
    /// schede conservate sui relay (vedi `p2p::Room::card_signer`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub card_secret: String,
    /// colore della propria monoposto (ARGB); 0 = accento di sistema (o un colore fisso)
    #[serde(default)]
    pub car_color: u32,
    /// skin della monoposto nella vista a pixel (id dell'elenco delle skin), vuota = quella di base
    #[serde(default)]
    pub car_skin: String,
    /// abiti del pilota (id separati da virgole), vuoto = di serie
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub car_abiti: String,
    /// quando mezzo o abiti sono cambiati (0 = mai): tra i propri dispositivi vince il più recente
    #[serde(default)]
    pub locker_at: i64,
    /// acceso prima dei primi quadri a pixel e spento quando vanno: se all'avvio è ancora acceso,
    /// l'app si è chiusa mentre disegnava e si riparte dal circuito visto dall'alto
    #[serde(default)]
    pub px_guard: bool,
    /// «Study day» spento: niente scelta, scritte e avvisi (il bonus del giorno resta)
    #[serde(default)]
    pub sday_off: bool,
    /// colore del tema (ARGB); 0 = quello di sistema se c'è, altrimenti il blu predefinito
    #[serde(default)]
    pub theme_color: u32,
    /// chiaro o scuro: 0 = come il sistema, 1 = chiaro, 2 = scuro
    #[serde(default)]
    pub theme_mode: u8,
    /// animazioni ridotte: 0 = come il sistema («Rimuovi animazioni» di Android), 1 = sì, 2 = no
    #[serde(default)]
    pub reduce_motion: u8,
    /// foto profilo (hash del file in `photos/`), vuoto = nessuna
    #[serde(default)]
    pub photo: String,
    /// quando la foto profilo è stata cambiata (0 = mai): tra i propri dispositivi vince la più recente
    #[serde(default)]
    pub photo_at: i64,
    /// identificativo dell'utente nei gruppi di studio (fissato la prima volta, vedi
    /// `group::user_id`); cambia solo passando da quello del dispositivo a quello ricavato
    /// dalla password di sincronizzazione, e gli id precedenti restano in `prev_ids`
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub prev_ids: Vec<String>,
    /// da quando si usa `user_id` (0 = da prima che si registrasse, cioè il più vecchio):
    /// tra i propri dispositivi resta l'id più vecchio, quello che i gruppi già conoscono
    #[serde(default)]
    pub user_id_since: i64,
    /// id che si avrebbe con le versioni precedenti (ricavato dalla password quando la si
    /// scrive, solo su questo dispositivo): se un proprio gruppo lo conosce già, lo si riprende
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub legacy_uid: String,
    /// modalità concentrazione: app permesse durante il blocco e durata scelta (minuti)
    #[serde(default)]
    pub focus_allowed: Vec<String>,
    #[serde(default)]
    pub focus_minutes: u32,
    /// al pit stop le altre app sono libere (in pista torna il blocco)
    #[serde(default = "d_true")]
    pub focus_pit_free: bool,
    /// durante il blocco anche «Non disturbare» (Android; GNOME e KDE sul computer)
    #[serde(default)]
    pub focus_dnd: bool,
    /// versione delle note legali accettata (0 = mai)
    #[serde(default)]
    pub legal_accepted: u32,
    /// novità già viste (impronte dei punti) e se il registro è stato avviato
    #[serde(default)]
    pub news_seen: Vec<String>,
    #[serde(default)]
    pub news_init: bool,
    /// podio della squadra all'avvio: classifiche già mostrate su questo dispositivo
    #[serde(default)]
    pub podium_seen: crate::podium::Seen,
    /// simulazioni: gruppi di fonti spenti (`None` = mai scelto: spente le prove ufficiali, tenute
    /// da parte per le prove intere, e le domande scritte dall'AI)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sim_off_sources: Option<Vec<String>>,
    /// allenamento e ripasso: dopo un errore «Avanti» si attiva dopo qualche secondo
    #[serde(default = "d_true")]
    pub pause_after_wrong: bool,
    /// simulazioni: correzione a ogni domanda come nei quiz (spento = alla consegna, come
    /// all'esame)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sim_instant: bool,
    /// simulazioni senza limite di tempo
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sim_untimed: bool,
    /// materia del cronometro (voce dell'agenda); vuota: l'esame aperto
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subject: String,
    /// quiz del piano, delle unità, degli argomenti e personalizzato: gruppi di fonti spenti
    /// (vuoto = tutte accese)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quiz_off_sources: Vec<String>,
    /// numero di domande di base nei quiz di allenamento (0 = default 20)
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub quiz_practice_n: u32,
    /// simulazioni: prima le domande mai viste
    #[serde(default = "d_true")]
    pub sim_unseen_first: bool,
    /// simulazioni: se le fonti accese non bastano, completa con le altre (falso: prova più corta)
    #[serde(default = "d_true")]
    pub sim_fill_others: bool,
    /// simulazioni: peso delle unità scelto per materia (niente voce = di base: pacchetto, o a
    /// caso se il pacchetto non lo indica)
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sim_weights: std::collections::BTreeMap<String, crate::simweights::Weights>,
    /// simulazioni: materie lasciate fuori (vuoto = tutte dentro)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sim_off_subjects: Vec<String>,
    /// simulazioni: domande e minuti scelti a mano, per esame (niente voce = quelli del pacchetto)
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sim_shape: std::collections::BTreeMap<String, crate::simshape::Shape>,
    /// un'unità si apre come elenco invece che come mappa a tappe
    #[serde(default)]
    pub unit_list: bool,
    /// «Quanto vuoi essere spinto»: livello, voci, riposi
    #[serde(default)]
    pub nudge: crate::nudge::Nudge,
}

fn d_times() -> Vec<String> {
    crate::reminder::DEFAULT_TIMES.iter().map(|t| t.to_string()).collect()
}

fn d_true() -> bool {
    true
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}
fn d_rem_time() -> String {
    "18:30".into()
}
fn d_eve_time() -> String {
    "21:30".into()
}

fn d_api() -> String {
    "https://api.github.com".into()
}
// nessun repository predefinito: senza proprietario, repository e token la sincronizzazione
// e i feedback per Claude restano nascosti
fn d_owner() -> String {
    String::new()
}
fn d_repo() -> String {
    String::new()
}

impl Settings {
    /// Mezzo e abiti, per gli altri propri dispositivi. Scelti prima che si sincronizzassero
    /// valgono come i più vecchi possibile.
    pub fn locker(&self) -> crate::p2p::Locker {
        let chosen = !self.car_skin.is_empty() || !self.car_abiti.is_empty();
        let at = if self.locker_at == 0 && chosen { 1 } else { self.locker_at };
        crate::p2p::Locker { at, skin: self.car_skin.clone(), abiti: self.car_abiti.clone() }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            api_base: d_api(),
            owner: d_owner(),
            repo: d_repo(),
            branch: String::new(),
            github_on: false,
            token: String::new(),
            reminder_enabled: true,
            reminder_time: d_rem_time(),
            evening_time: d_eve_time(),
            reminder_times: d_times(),
            reminder_off: vec![],
            username: String::new(),
            device_id: String::new(),
            p2p_auto: true,
            p2p_password: String::new(),
            p2p_room_key: String::new(),
            relays: vec![],
            direct_only: false,
            card_secret: String::new(),
            car_color: 0,
            car_skin: String::new(),
            car_abiti: String::new(),
            locker_at: 0,
            px_guard: false,
            sday_off: false,
            theme_color: 0,
            theme_mode: 0,
            reduce_motion: 0,
            photo: String::new(),
            photo_at: 0,
            user_id: String::new(),
            prev_ids: vec![],
            user_id_since: 0,
            legacy_uid: String::new(),
            focus_allowed: vec![],
            focus_minutes: 0,
            focus_pit_free: true,
            focus_dnd: false,
            legal_accepted: 0,
            news_seen: vec![],
            news_init: false,
            podium_seen: Default::default(),
            sim_off_sources: None,
            quiz_off_sources: vec![],
            quiz_practice_n: 0,
            pause_after_wrong: true,
            sim_instant: false,
            sim_untimed: false,
            subject: String::new(),
            sim_unseen_first: true,
            sim_fill_others: true,
            sim_weights: Default::default(),
            sim_off_subjects: vec![],
            sim_shape: Default::default(),
            unit_list: false,
            nudge: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MirrorIndex {
    /// true dopo la prima sincronizzazione riuscita: da lì i contenuti vengono dal repo
    #[serde(default)]
    pub synced_once: bool,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncState {
    #[serde(default)]
    pub last_ok: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub branch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxEntry {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct Store {
    /// cartella dell'esame (contenuti e progressi)
    pub root: PathBuf,
    /// cartella dati dell'app (impostazioni comuni)
    pub base: PathBuf,
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(p: &Path) -> T {
    fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn write_atomic_private(p: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_mode(p, bytes, true)
}

fn write_atomic_mode(p: &Path, bytes: &[u8], private: bool) -> io::Result<()> {
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir)?;
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
    }
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    if private {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("file");
        let tmp = p.with_file_name(format!(".{name}.{}.tmp", crate::p2p::random_id()));
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        let res = f.write_all(bytes).and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = res {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        if let Err(e) = std::fs::rename(&tmp, p) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        return Ok(());
    }
    #[cfg(not(unix))]
    let _ = private;
    crate::vfs::write(p, bytes)
}

fn write_atomic(p: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_mode(p, bytes, false)
}

pub fn safe_rel(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', ':', '\0'])
        && !path.split('/').any(|s| s == ".." || s == "." || s.is_empty())
}

impl Store {
    /// Archivio in un'unica cartella (impostazioni comprese).
    pub fn open(root: impl Into<PathBuf>) -> io::Result<Store> {
        let root = root.into();
        Self::open_in(root.clone(), root)
    }

    /// Archivio di un esame (`root`) con le impostazioni comuni in `base`.
    pub fn open_in(base: impl Into<PathBuf>, root: impl Into<PathBuf>) -> io::Result<Store> {
        let (base, root) = (base.into(), root.into());
        fs::create_dir_all(&root.join("mirror"))?;
        fs::create_dir_all(&root.join("outbox"))?;
        Ok(Store { root, base })
    }

    /// Ramo del repository GitHub da cui si sincronizza questo esame (`repo.json` nella sua
    /// cartella); vuoto = quello delle impostazioni o il predefinito del repository.
    pub fn exam_branch(&self) -> String {
        fs::read_to_string(&self.root.join("repo.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["branch"].as_str().map(str::to_string))
            .unwrap_or_default()
    }

    pub fn set_exam_branch(&self, branch: &str) -> io::Result<()> {
        write_atomic(
            &self.root.join("repo.json"),
            serde_json::json!({ "branch": branch.trim() }).to_string().as_bytes(),
        )
    }

    pub fn settings(&self) -> Settings {
        fs::read_to_string(&self.base.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        write_atomic_mode(&self.base.join("settings.json"), serde_json::to_string_pretty(s)?.as_bytes(), true)
    }

    pub fn index(&self) -> MirrorIndex {
        read_json(&self.root.join("mirror_index.json"))
    }

    pub fn save_index(&self, idx: &MirrorIndex) -> io::Result<()> {
        write_atomic(&self.root.join("mirror_index.json"), serde_json::to_string_pretty(idx)?.as_bytes())
    }

    pub fn sync_state(&self) -> SyncState {
        read_json(&self.root.join("sync_state.json"))
    }

    pub fn save_sync_state(&self, s: &SyncState) -> io::Result<()> {
        write_atomic(&self.root.join("sync_state.json"), serde_json::to_string_pretty(s)?.as_bytes())
    }

    pub fn mirror_path(&self, repo_path: &str) -> Option<PathBuf> {
        safe_rel(repo_path).then(|| self.root.join("mirror").join(repo_path))
    }

    pub fn write_mirror(&self, repo_path: &str, bytes: &[u8]) -> io::Result<()> {
        let p = self
            .mirror_path(repo_path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "percorso non valido"))?;
        write_atomic_mode(&p, bytes, repo_path.starts_with("progress/groups/"))
    }

    /// Tutti i file del mirror che la sincronizzazione segue (contenuti, libri, progressi),
    /// con il loro percorso nel repository: per salvare un esame in un ramo nuovo.
    pub fn mirror_files(&self) -> Vec<(String, Vec<u8>)> {
        let base = self.root.join("mirror");
        let mut out: Vec<(String, Vec<u8>)> = fs::walk_files(&base)
            .into_iter()
            .filter_map(|p| {
                let rel = p.strip_prefix(&base).ok()?.to_string_lossy().replace('\\', "/");
                if !crate::sync::tracked(&rel) {
                    return None;
                }
                Some((rel, fs::read(&p).ok()?))
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    pub fn remove_mirror(&self, repo_path: &str) {
        if let Some(p) = self.mirror_path(repo_path) {
            let _ = fs::remove_file(&p);
        }
    }

    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
        for p in fs::walk_files(dir) {
            if p.extension().is_some_and(|x| x == "json") {
                if let Ok(rel) = p.strip_prefix(base) {
                    out.push((rel.to_string_lossy().replace('\\', "/"), p.clone()));
                }
            }
        }
    }

    /// File di contenuto: dal mirror se già sincronizzato, altrimenti quelli inclusi nell'app.
    pub fn content_files(&self, bundled: &[(&str, &str)]) -> Vec<(String, String)> {
        if self.index().synced_once {
            let mut out = Vec::new();
            let base = self.root.join("mirror");
            let mut files = Vec::new();
            Self::walk(&base.join("content"), &base, &mut files);
            for (rel, p) in files {
                if let Ok(t) = fs::read_to_string(&p) {
                    out.push((rel, t));
                }
            }
            if out.iter().any(|(p, _)| p == "content/syllabus.json") {
                return out;
            }
        }
        bundled.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect()
    }

    pub fn sessions(&self) -> (Vec<Session>, Vec<String>) {
        let base = self.root.join("mirror");
        let mut files = Vec::new();
        Self::walk(&base.join("progress").join("sessions"), &base, &mut files);
        let mut out = Vec::new();
        let mut errs = Vec::new();
        for (rel, p) in files {
            match fs::read_to_string(&p).map(|t| serde_json::from_str::<Session>(&t)) {
                Ok(Ok(s)) => out.push(s),
                Ok(Err(e)) => errs.push(format!("{rel}: {e}")),
                Err(e) => errs.push(format!("{rel}: {e}")),
            }
        }
        (out, errs)
    }

    pub fn assessment(&self) -> Option<Assessment> {
        let p = self.root.join("mirror/progress/assessment.json");
        let t = fs::read_to_string(&p).ok()?;
        serde_json::from_str(&t).ok()
    }

    /// Salva un file nuovo nel mirror e lo mette in coda per il commit.
    pub fn record_file(&self, id: &str, path: String, bytes: Vec<u8>, message: &str) -> io::Result<()> {
        self.write_mirror(&path, &bytes)?;
        let mut idx = self.index();
        idx.files.insert(path.clone(), git_blob_sha(&bytes));
        self.save_index(&idx)?;
        let entry = OutboxEntry { path, message: message.to_string() };
        write_atomic(
            &self.root.join("outbox").join(format!("{id}.json")),
            serde_json::to_string_pretty(&entry)?.as_bytes(),
        )
    }

    pub fn record_session(&self, s: &Session, message: &str) -> io::Result<()> {
        self.record_file(&s.id, s.repo_path(), s.to_json().into_bytes(), message)
    }

    pub fn record_feedback(&self, f: &Feedback) -> io::Result<()> {
        self.record_file(&f.id, f.repo_path(), f.to_json().into_bytes(), &f.commit_message())
    }

    pub fn feedbacks(&self) -> Vec<Feedback> {
        let base = self.root.join("mirror");
        let mut files = Vec::new();
        Self::walk(&base.join("progress").join("feedback"), &base, &mut files);
        let mut v: Vec<Feedback> = files
            .iter()
            .filter_map(|(_, p)| fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()))
            .collect();
        v.sort_by_key(|f| std::cmp::Reverse(f.created_at));
        v
    }

    pub fn feedback_status(&self) -> FeedbackStatus {
        read_json(&self.root.join("mirror/progress/feedback_status.json"))
    }

    /// Completamenti contestati e non respinti (vedi `contest.rs`).
    pub fn accepted(&self) -> crate::contest::Accepted {
        crate::contest::Accepted::from_feedback(&self.feedbacks(), &self.feedback_status())
    }

    /// Completamenti contestati e respinti al controllo.
    pub fn rejected(&self) -> crate::contest::Accepted {
        crate::contest::Accepted::rejected_in(&self.feedbacks(), &self.feedback_status())
    }

    pub fn is_pending(&self, repo_path: &str) -> bool {
        self.outbox().iter().any(|(_, e)| e.path == repo_path)
    }

    pub fn outbox(&self) -> Vec<(PathBuf, OutboxEntry)> {
        let mut v: Vec<(PathBuf, OutboxEntry)> = fs::list_dir(&self.root.join("outbox"))
            .into_iter()
            .filter_map(|p| {
                let t = fs::read_to_string(&p).ok()?;
                let entry: OutboxEntry = serde_json::from_str(&t).ok()?;
                Some((p, entry))
            })
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }

    pub fn read_mirror(&self, repo_path: &str) -> Option<Vec<u8>> {
        fs::read(&self.mirror_path(repo_path)?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_rel_rejects_traversal_and_specials() {
        assert!(safe_rel("content/syllabus.json"));
        assert!(!safe_rel(""));
        assert!(!safe_rel("/etc/passwd"));
        assert!(!safe_rel("../secret"));
        assert!(!safe_rel("a/./b"));
        assert!(!safe_rel("a\\b"));
        assert!(!safe_rel("C:foo"));
        assert!(!safe_rel("a\0b"));
    }

    #[cfg(unix)]
    #[test]
    fn save_settings_and_groups_are_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("tp-store-perm-{}", crate::p2p::random_id()));
        let store = Store::open(&dir).unwrap();
        store.save_settings(&Settings::default()).unwrap();
        let mode = std::fs::metadata(dir.join("settings.json")).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        store.write_mirror("progress/groups/g1.json", b"{}").unwrap();
        let gmode = std::fs::metadata(dir.join("mirror/progress/groups/g1.json")).unwrap().permissions().mode() & 0o777;
        assert_eq!(gmode, 0o600);
        // No temp files left behind
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quiz_practice_n_default_roundtrip_and_backup_key() {
        let def = Settings::default();
        assert_eq!(def.quiz_practice_n, 0);
        let j0 = serde_json::to_value(&def).unwrap();
        assert!(j0.get("quiz_practice_n").is_none());
        let mut s = def;
        s.quiz_practice_n = 30;
        let j30 = serde_json::to_string(&s).unwrap();
        assert!(j30.contains("\"quiz_practice_n\":30"));
        let back: Settings = serde_json::from_str(&j30).unwrap();
        assert_eq!(back.quiz_practice_n, 30);
    }
}
