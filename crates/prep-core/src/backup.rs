//! Backup completo dell'app in un file (`.json.gz`), con le parti scelte, e ripristino: per
//! chi deve disinstallare o cambiare telefono senza un repository GitHub o un altro proprio
//! dispositivo da cui sincronizzarsi.
//!
//! ```text
//! { "format": "tremendous-preparator-backup", "version": 1, "created": "…",
//!   "exams": [ { "id": "…", "name": "…", "contents": { "content/…": "…" }, "progress": { "progress/…": "…" } } ],
//!   "settings": { …preferenze… }, "identity": { …profilo e chiavi… },
//!   "groups": { …groups.json… }, "history": { …storico di studio… },
//!   "agenda": { …esami e appelli… } }
//! ```
//!
//! Il file arriva dall'esterno (selettore, «Apri con»): tutto si controlla come per i
//! pacchetti. Contenuti → passano da [`crate::pack::import`] (sostituiscono quelli
//! dell'esame); progressi → si aggiungono solo i file che mancano, mai sovrascritti;
//! preferenze → solo i campi di [`SETTINGS_KEYS`]; il token GitHub e l'id del dispositivo
//! non entrano mai nel backup. Profilo e gruppi contengono chiavi: parte a sé, da tenere per sé.

use crate::exams::{self, Registry};
use crate::group::{Groups, StudyLog};
use crate::p2p::shareable_path;
use crate::store::{Settings, Store};
use crate::vfs;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;

pub const FORMAT: &str = "tremendous-preparator-backup";
const MAX_JSON: usize = 512 << 20;
const MAX_FILES: usize = 200_000;
const MAX_EXAMS: usize = 64;

/// Preferenze che si portano da un dispositivo all'altro (niente token, id, chiavi, server).
pub const SETTINGS_KEYS: &[&str] = &[
    "reminder_enabled",
    "reminder_time",
    "evening_time",
    "reminder_times",
    "reminder_off",
    "nudge",
    "unit_list",
    "username",
    "car_color",
    "car_skin",
    "car_abiti",
    "locker_at",
    "theme_color",
    "theme_mode",
    "reduce_motion",
    "photo",
    "photo_at",
    "focus_allowed",
    "focus_minutes",
    "focus_pit_free",
    "focus_dnd",
    "sim_off_sources",
    "quiz_off_sources",
    "quiz_practice_n",
    "pause_after_wrong",
    "sim_instant",
    "sim_untimed",
    "sim_unseen_first",
    "sim_fill_others",
    "sim_shape",
    "sim_off_subjects",
    "p2p_auto",
    "direct_only",
];

/// Profilo e collegamenti: chi sei nei gruppi, la stanza dei tuoi dispositivi, il repository
/// (senza token). Parte separata perché contiene chiavi.
pub const IDENTITY_KEYS: &[&str] = &[
    "user_id",
    "prev_ids",
    "user_id_since",
    "legacy_uid",
    "p2p_password",
    "p2p_room_key",
    "relays",
    "api_base",
    "owner",
    "repo",
    "branch",
    "github_on",
];

/// Parti scelte (per creare o per ripristinare).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub contents: bool,
    pub progress: bool,
    pub settings: bool,
    pub identity: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExamBackup {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contents: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub progress: BTreeMap<String, String>,
}

/// Storico dello studio (cronometro, punti, cosa si è studiato): mai lo stato in corso.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct History {
    #[serde(default)]
    pub days: BTreeMap<String, u64>,
    #[serde(default)]
    pub pits: BTreeMap<String, Vec<u64>>,
    #[serde(default)]
    pub what: BTreeMap<String, BTreeMap<String, u64>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub by_exam: BTreeMap<String, BTreeMap<String, u64>>,
    #[serde(default)]
    pub pts: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Backup {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub exams: Vec<ExamBackup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Map<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<Map<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<Groups>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<History>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agenda: Option<crate::agenda::Agenda>,
}

/// Cosa c'è in un backup (per il foglio di ripristino).
#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub created: String,
    /// (id, nome, file di contenuti, file di progressi, sessioni)
    pub exams: Vec<(String, String, usize, usize, usize)>,
    pub contents: bool,
    pub progress: bool,
    pub settings: bool,
    pub identity: bool,
    pub groups: usize,
}

/// Esito del ripristino.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Restored {
    /// esami (id, nome) creati o con i contenuti sostituiti
    pub exams: Vec<(String, String)>,
    pub progress_added: usize,
    pub progress_kept: usize,
    pub settings: bool,
    pub identity: bool,
    pub groups_added: usize,
    pub days_added: usize,
    /// il token GitHub di questo dispositivo è stato tolto (server diverso nel backup)
    pub token_cleared: bool,
}

fn select(map: &Map<String, Value>, keys: &[&str]) -> Map<String, Value> {
    keys.iter().filter_map(|k| map.get(*k).map(|v| (k.to_string(), v.clone()))).collect()
}

fn load_settings(base: &Path) -> Settings {
    vfs::read_to_string(&base.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn settings_value(base: &Path) -> Map<String, Value> {
    match serde_json::to_value(load_settings(base)) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

/// Crea il backup delle parti scelte, compresso.
pub fn create(base: &Path, parts: Parts, app_version: &str) -> Result<Vec<u8>, String> {
    let reg = Registry::load(base).unwrap_or_default();
    let mut exams_out = Vec::new();
    if parts.contents || parts.progress {
        for e in &reg.exams {
            let root = exams::dir(base, &e.id);
            let mirror = root.join("mirror");
            let mut eb = ExamBackup { id: e.id.clone(), name: e.name.clone(), ..Default::default() };
            if parts.contents && vfs::exists(&mirror.join("content/syllabus.json")) {
                eb.contents = crate::pack::filtered_files(&mirror, &crate::pack::PackFilter::default())?;
            }
            if parts.progress {
                for p in vfs::walk_files(&mirror.join("progress")) {
                    let Ok(rel) = p.strip_prefix(&mirror) else { continue };
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    if shareable_path(&rel) {
                        if let Ok(t) = vfs::read_to_string(&p) {
                            eb.progress.insert(rel, t);
                        }
                    }
                }
            }
            if !eb.contents.is_empty() || !eb.progress.is_empty() {
                exams_out.push(eb);
            }
        }
    }
    let set = settings_value(base);
    let b = Backup {
        format: FORMAT.into(),
        version: 1,
        created: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        app_version: app_version.into(),
        exams: exams_out,
        settings: parts.settings.then(|| select(&set, SETTINGS_KEYS)),
        identity: parts.identity.then(|| select(&set, IDENTITY_KEYS)),
        groups: parts.identity.then(|| Groups::load(base)),
        history: parts.identity.then(|| {
            let log = StudyLog::load(base);
            History { days: log.days, pits: log.pits, what: log.what, by_exam: log.by_exam, pts: log.pts }
        }),
        agenda: parts.identity.then(|| crate::agenda::Agenda::load(base)),
    };
    let json = serde_json::to_vec(&b).map_err(|e| e.to_string())?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&json).map_err(|e| e.to_string())?;
    gz.finish().map_err(|e| e.to_string())
}

/// Legge e controlla un backup (file non fidato: limiti, percorsi, id degli esami).
pub fn parse(bytes: &[u8]) -> Result<Backup, String> {
    let mut json = Vec::new();
    if bytes.starts_with(&[0x1f, 0x8b]) {
        flate2::read::GzDecoder::new(bytes)
            .take((MAX_JSON + 1) as u64)
            .read_to_end(&mut json)
            .map_err(|e| format!("file compresso non leggibile: {e}"))?;
    } else {
        json = bytes.to_vec();
    }
    if json.len() > MAX_JSON {
        return Err("backup troppo grande".into());
    }
    let b: Backup =
        serde_json::from_slice(&json).map_err(|_| "non è un backup di Tremendous Preparator".to_string())?;
    if b.format != FORMAT {
        return Err("non è un backup di Tremendous Preparator".into());
    }
    if b.version > 1 {
        return Err("backup creato da una versione più recente dell'app: aggiornala".into());
    }
    if b.exams.len() > MAX_EXAMS {
        return Err("backup con troppi esami".into());
    }
    let files: usize = b.exams.iter().map(|e| e.contents.len() + e.progress.len()).sum();
    if files > MAX_FILES {
        return Err("backup con troppi file".into());
    }
    for e in &b.exams {
        if e.id.is_empty() || exams::slug(&e.id) != e.id {
            return Err(format!("esame con un identificativo non valido: {}", e.id));
        }
        if let Some(bad) = e.contents.keys().find(|p| !crate::pack::in_pack(p)) {
            return Err(format!("percorso non ammesso nei contenuti: {bad}"));
        }
        if let Some(bad) = e.progress.keys().find(|p| !shareable_path(p)) {
            return Err(format!("percorso non ammesso nei progressi: {bad}"));
        }
    }
    Ok(b)
}

/// Il file è un backup (e non un pacchetto contenuti)?
pub fn is_backup(bytes: &[u8]) -> bool {
    // basta l'inizio del JSON: il formato è il primo campo
    let mut head = Vec::new();
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let _ = flate2::read::GzDecoder::new(bytes).take(256).read_to_end(&mut head);
    } else {
        head = bytes.iter().take(256).copied().collect();
    }
    String::from_utf8_lossy(&head).contains(&format!("\"format\":\"{FORMAT}\""))
}

pub fn inspect(bytes: &[u8]) -> Result<Summary, String> {
    let b = parse(bytes)?;
    Ok(Summary {
        created: b.created.clone(),
        exams: b
            .exams
            .iter()
            .map(|e| {
                let sessions = e.progress.keys().filter(|p| p.starts_with("progress/sessions/")).count();
                (e.id.clone(), e.name.clone(), e.contents.len(), e.progress.len(), sessions)
            })
            .collect(),
        contents: b.exams.iter().any(|e| !e.contents.is_empty()),
        progress: b.exams.iter().any(|e| !e.progress.is_empty()),
        settings: b.settings.is_some(),
        identity: b.identity.is_some(),
        groups: b.groups.as_ref().map(|g| g.groups.len()).unwrap_or(0),
    })
}

/// Ripristina le parti scelte, file compresi: comodo per il terminale e i test. L'app usa le
/// due metà ([`restore_files`] in background, [`restore_profile`] con il proprio stato).
pub fn restore(base: &Path, bytes: &[u8], parts: Parts, github: &dyn Fn(&str) -> bool) -> Result<Restored, String> {
    let b = parse(bytes)?;
    let mut out = restore_files(base, &b, parts, github)?;
    let mut groups = Groups::load(base);
    let mut log = StudyLog::load(base);
    let p = restore_profile(base, &b, parts, &mut groups, &mut log)?;
    if p.groups_added > 0 {
        groups.save(base).map_err(|e| e.to_string())?;
    }
    if p.days_added > 0 {
        log.save(base).map_err(|e| e.to_string())?;
    }
    out.settings = p.settings;
    out.identity = p.identity;
    out.groups_added = p.groups_added;
    out.days_added = p.days_added;
    out.token_cleared = p.token_cleared;
    Ok(out)
}

/// Contenuti e progressi degli esami (e il registro degli esami). `github(id)`: quell'esame si
/// sincronizza con GitHub (i progressi ripristinati che il repository non ha vanno allora anche
/// in coda di invio).
pub fn restore_files(base: &Path, b: &Backup, parts: Parts, github: &dyn Fn(&str) -> bool) -> Result<Restored, String> {
    let mut out = Restored::default();
    let mut reg = Registry::load(base).unwrap_or_default();
    for e in &b.exams {
        let installed = reg.get(&e.id).is_some();
        let want_contents = parts.contents && !e.contents.is_empty();
        // progressi di un esame senza contenuti qui né nel backup: niente dove metterli
        if !installed && !want_contents {
            continue;
        }
        let store = Store::open_in(base, exams::dir(base, &e.id)).map_err(|err| err.to_string())?;
        if want_contents {
            let raw = crate::pack::raw("ripristinato da un backup", e.contents.clone());
            let (id, name) = crate::pack::exam_of(&raw)?;
            if id != e.id {
                return Err(format!("i contenuti di «{}» sono di un altro esame ({id})", e.name));
            }
            crate::pack::import(&store, &raw)?;
            reg.add(&id, &name);
            out.exams.push((id, name));
        }
        if parts.progress {
            let push = github(&e.id);
            let idx = store.index();
            for (p, t) in &e.progress {
                if serde_json::from_str::<Value>(t).is_err() {
                    continue;
                }
                if store.mirror_path(p).is_some_and(|f| vfs::exists(&f)) {
                    out.progress_kept += 1;
                    continue;
                }
                let ok = if push && !idx.files.contains_key(p) {
                    let id = format!("restore-{}", p.replace(['/', '.'], "_"));
                    store.record_file(&id, p.clone(), t.as_bytes().to_vec(), "progressi ripristinati da un backup")
                } else {
                    store.write_mirror(p, t.as_bytes())
                };
                if ok.is_ok() {
                    out.progress_added += 1;
                }
            }
        }
    }
    if !out.exams.is_empty() {
        if reg.active.is_empty() || reg.get(&reg.active).is_none() {
            reg.active = out.exams[0].0.clone();
        }
        reg.save(base).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Preferenze (salvate subito), profilo, gruppi e storico: questi ultimi due si uniscono allo
/// stato passato, che il chiamante salva (l'app li tiene in memoria). Solo aggiunte: gruppi che
/// mancano (non quelli lasciati), giorni che mancano; mai la concentrazione in corso.
pub fn restore_profile(
    base: &Path,
    b: &Backup,
    parts: Parts,
    groups: &mut Groups,
    log: &mut StudyLog,
) -> Result<Restored, String> {
    let mut out = Restored::default();
    let mut set = settings_value(base);
    let mut set_changed = false;
    if parts.settings {
        if let Some(s) = &b.settings {
            for (k, v) in select(s, SETTINGS_KEYS) {
                set.insert(k, v);
            }
            out.settings = true;
            set_changed = true;
        }
    }
    if parts.identity {
        if let Some(id) = &b.identity {
            let id = select(id, IDENTITY_KEYS);
            // il token di questo dispositivo non va mai verso un server diverso
            let old_api = set.get("api_base").cloned();
            if id.get("api_base").is_some_and(|a| Some(a) != old_api.as_ref()) {
                set.insert("token".into(), Value::String(String::new()));
                out.token_cleared = true;
            }
            let old_uid = set.get("user_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            for (k, v) in id {
                set.insert(k, v);
            }
            // l'id di questa installazione resta tra i precedenti
            let new_uid = set.get("user_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !old_uid.is_empty() && old_uid != new_uid {
                let mut prev: Vec<Value> = set.get("prev_ids").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                if !prev.iter().any(|p| p.as_str() == Some(old_uid.as_str())) {
                    prev.push(Value::String(old_uid));
                }
                set.insert("prev_ids".into(), Value::Array(prev));
            }
            out.identity = true;
            set_changed = true;
        }
        if let Some(g) = &b.groups {
            for grp in &g.groups {
                if !groups.groups.iter().any(|x| x.code == grp.code) && !groups.left.contains_key(&grp.code) {
                    groups.groups.push(grp.clone());
                    out.groups_added += 1;
                }
            }
            if groups.active.is_empty() && groups.groups.iter().any(|x| x.code == g.active) {
                groups.active = g.active.clone();
            }
        }
        // esami e appelli: vince la modifica più recente, voce per voce
        if let Some(a) = &b.agenda {
            let mut mine = crate::agenda::Agenda::load(base);
            if mine.merge(a, chrono::Utc::now().timestamp()) {
                mine.save(base).map_err(|e| e.to_string())?;
            }
        }
        if let Some(h) = &b.history {
            for (d, s) in &h.days {
                if !log.days.contains_key(d) {
                    log.days.insert(d.clone(), *s);
                    out.days_added += 1;
                    if let Some(p) = h.pts.get(d) {
                        log.pts.insert(d.clone(), *p);
                    }
                    if let Some(p) = h.pits.get(d) {
                        log.pits.insert(d.clone(), p.clone());
                    }
                    if let Some(w) = h.what.get(d) {
                        log.what.insert(d.clone(), w.clone());
                    }
                    if let Some(w) = h.by_exam.get(d) {
                        log.by_exam.insert(d.clone(), w.clone());
                    }
                }
            }
        }
    }
    if set_changed {
        // token e id del dispositivo restano quelli di qui (non sono nelle chiavi ammesse)
        let s: Settings =
            serde_json::from_value(Value::Object(set)).map_err(|e| format!("impostazioni non valide: {e}"))?;
        let json = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
        crate::store::write_atomic_private(&base.join("settings.json"), json.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// il segnale di ripiego della gara a pixel resta sul dispositivo; la vecchia scelta «vista
    /// classica» (`px_view`) nelle impostazioni salvate si ignora: la gara è sempre a pixel
    #[test]
    fn ripiego_pixel_solo_sul_dispositivo() {
        assert!(!SETTINGS_KEYS.contains(&"px_guard"));
        let s: crate::store::Settings = serde_json::from_str(r#"{"px_view":2,"px_beta_seen":true}"#).unwrap();
        assert!(!s.px_guard);
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("prep-backup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const ALL: Parts = Parts { contents: true, progress: true, settings: true, identity: true };
    const NO: &dyn Fn(&str) -> bool = &|_| false;

    /// Un'installazione con l'esame d'esempio, due sessioni, impostazioni, un gruppo e storico.
    fn device(name: &str) -> PathBuf {
        let base = tmp(name);
        let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/esempio");
        let (gz, _) = crate::pack::build(&ex, "t").unwrap();
        let (id, nm) = crate::pack::exam_of(&gz).unwrap();
        let st = Store::open_in(&base, exams::dir(&base, &id)).unwrap();
        crate::pack::import(&st, &gz).unwrap();
        let mut reg = Registry::default();
        reg.upsert(&id, &nm);
        reg.save(&base).unwrap();
        st.write_mirror("progress/sessions/2026-12/a.json", b"{\"id\":\"a\"}").unwrap();
        st.write_mirror("progress/sessions/2026-12/b.json", b"{\"id\":\"b\"}").unwrap();
        st.write_mirror("progress/assessment.json", b"{\"v\":1}").unwrap();
        let mut s = st.settings();
        s.username = "Alex".into();
        s.token = "SEGRETO".into();
        s.device_id = "dev-A".into();
        s.user_id = "uid-A".into();
        s.theme_mode = 2;
        st.save_settings(&s).unwrap();
        let mut g = Groups::default();
        g.groups.push(crate::group::Group { code: "ABCD".into(), name: "Studio".into(), ..Default::default() });
        g.active = "ABCD".into();
        g.save(&base).unwrap();
        let mut log = StudyLog::default();
        log.days.insert("2026-12-01".into(), 3600);
        log.pts.insert("2026-12-01".into(), 4000.0);
        log.focus = Some(crate::group::FocusBlock { start: 1, until: i64::MAX, ..Default::default() });
        log.by_exam.insert("2026-12-01".into(), [("x1".to_string(), 3600)].into());
        log.save(&base).unwrap();
        let mut agenda = crate::agenda::Agenda::default();
        agenda.edit(
            "x1",
            &Default::default(),
            &crate::agenda::Exam { name: "Diritto".into(), ..Default::default() },
            9,
        );
        agenda.save(&base).unwrap();
        base
    }

    fn exam_id(base: &Path) -> String {
        Registry::load(base).unwrap().active
    }

    #[test]
    fn full_roundtrip_on_fresh_install() {
        let a = device("a");
        let bytes = create(&a, ALL, "1.0").unwrap();
        assert!(is_backup(&bytes));
        assert!(!is_backup(
            &crate::pack::build(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/esempio").as_path(), "x")
                .unwrap()
                .0
        ));
        let text = String::from_utf8_lossy(&{
            let mut v = Vec::new();
            flate2::read::GzDecoder::new(&bytes[..]).read_to_end(&mut v).unwrap();
            v
        })
        .to_string();
        assert!(!text.contains("SEGRETO") && !text.contains("dev-A"), "token e id dispositivo mai nel backup");
        assert!(!text.contains("\"focus\""), "niente concentrazione in corso");
        let sum = inspect(&bytes).unwrap();
        assert_eq!(sum.exams.len(), 1);
        assert_eq!(sum.exams[0].4, 2);
        assert!(sum.contents && sum.progress && sum.settings && sum.identity);
        assert_eq!(sum.groups, 1);

        // installazione nuova: nessun esame, un altro id utente
        let b = tmp("b");
        let st = Store::open_in(&b, exams::dir(&b, "")).unwrap();
        let mut s = st.settings();
        s.user_id = "uid-B".into();
        s.device_id = "dev-B".into();
        st.save_settings(&s).unwrap();
        let r = restore(&b, &bytes, ALL, NO).unwrap();
        assert_eq!(r.exams.len(), 1);
        assert_eq!(r.progress_added, 3);
        assert_eq!((r.groups_added, r.days_added), (1, 1));
        let id = exam_id(&b);
        assert_eq!(id, exam_id(&a));
        let st = Store::open_in(&b, exams::dir(&b, &id)).unwrap();
        assert!(st.mirror_path("content/syllabus.json").unwrap().exists());
        assert_eq!(st.sessions().0.len(), 0, "file finti, ma presenti:");
        assert!(st.mirror_path("progress/sessions/2026-12/a.json").unwrap().exists());
        let s = st.settings();
        assert_eq!((s.username.as_str(), s.theme_mode), ("Alex", 2));
        assert_eq!(s.user_id, "uid-A", "identità ripristinata");
        assert!(s.prev_ids.contains(&"uid-B".to_string()));
        assert_eq!(s.device_id, "dev-B", "l'id del dispositivo resta quello di qui");
        assert!(s.token.is_empty());
        let log = StudyLog::load(&b);
        assert_eq!(log.days.get("2026-12-01"), Some(&3600));
        assert_eq!(log.by_exam["2026-12-01"]["x1"], 3600);
        assert_eq!(crate::agenda::Agenda::load(&b).exams["x1"].name, "Diritto");
        assert!(log.focus.is_none());
        assert_eq!(Groups::load(&b).groups.len(), 1);
        assert!(SETTINGS_KEYS.contains(&"quiz_practice_n"));

        // un secondo ripristino non cambia nulla
        let r2 = restore(&b, &bytes, Parts { contents: false, ..ALL }, NO).unwrap();
        assert_eq!((r2.progress_added, r2.progress_kept, r2.groups_added, r2.days_added), (0, 3, 0, 0));
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn progress_never_overwritten_and_parts_respected() {
        let a = device("pa");
        let bytes =
            create(&a, Parts { contents: false, progress: true, settings: false, identity: false }, "1").unwrap();
        let sum = inspect(&bytes).unwrap();
        assert!(!sum.contents && sum.progress && !sum.settings && !sum.identity);
        // stesso esame già installato, con un file diverso allo stesso percorso
        let b = device("pb");
        let id = exam_id(&b);
        let st = Store::open_in(&b, exams::dir(&b, &id)).unwrap();
        st.write_mirror("progress/assessment.json", b"{\"v\":2}").unwrap();
        std::fs::remove_file(st.mirror_path("progress/sessions/2026-12/b.json").unwrap()).unwrap();
        let r = restore(&b, &bytes, ALL, NO).unwrap();
        assert_eq!((r.progress_added, r.progress_kept), (1, 2));
        assert_eq!(std::fs::read(st.mirror_path("progress/assessment.json").unwrap()).unwrap(), b"{\"v\":2}");
        assert!(r.exams.is_empty() && !r.settings && !r.identity);
        // con GitHub acceso: il file ripristinato va anche in coda di invio
        std::fs::remove_file(st.mirror_path("progress/sessions/2026-12/b.json").unwrap()).unwrap();
        let r = restore(&b, &bytes, ALL, &|_| true).unwrap();
        assert_eq!(r.progress_added, 1);
        assert!(st.is_pending("progress/sessions/2026-12/b.json"));
        // progressi di un esame che qui non c'è (e senza contenuti nel backup): saltati
        let c = tmp("pc");
        let r = restore(&c, &bytes, ALL, NO).unwrap();
        assert_eq!(r.progress_added, 0);
        for d in [a, b, c] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn hostile_files_rejected() {
        let mk = |v: Value| {
            let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            gz.write_all(v.to_string().as_bytes()).unwrap();
            gz.finish().unwrap()
        };
        let b = tmp("h");
        let bad = [
            serde_json::json!({"format": FORMAT, "version": 1, "exams": [{"id": "../x", "name": "x"}]}),
            serde_json::json!({"format": FORMAT, "version": 1, "exams": [{"id": "x", "name": "x",
                "progress": {"progress/../../settings.json": "{}"}}]}),
            serde_json::json!({"format": FORMAT, "version": 1, "exams": [{"id": "x", "name": "x",
                "contents": {"../evil.json": "{}"}}]}),
            serde_json::json!({"format": FORMAT, "version": 9}),
            serde_json::json!({"format": "altro", "version": 1}),
        ];
        for v in bad {
            assert!(restore(&b, &mk(v.clone()), ALL, NO).is_err(), "{v}");
        }
        assert!(restore(&b, b"spazzatura", ALL, NO).is_err());
        // identità con un altro server: il token di qui viene tolto, non mandato altrove
        let st = Store::open_in(&b, exams::dir(&b, "")).unwrap();
        let mut s = st.settings();
        s.token = "MIO".into();
        st.save_settings(&s).unwrap();
        let v = serde_json::json!({"format": FORMAT, "version": 1,
            "identity": {"api_base": "https://evil.example", "token": "X", "device_id": "Y"},
            "settings": {"username": "Z", "token": "X2"}});
        let r = restore(&b, &mk(v), ALL, NO).unwrap();
        assert!(r.token_cleared);
        let s = st.settings();
        assert!(s.token.is_empty() && s.device_id != "Y" && s.username == "Z");
        let _ = std::fs::remove_dir_all(b);
    }
}
