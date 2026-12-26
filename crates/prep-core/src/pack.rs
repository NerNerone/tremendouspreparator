//! Pacchetto contenuti: quiz, flashcard e libri in un unico file (`.json.gz`), così i
//! contenuti si aggiornano anche senza token GitHub e senza reinstallare l'app.
//!
//! ```text
//! { "format": "tremendous-preparator-contenuti", "version": 1,
//!   "created": "2026-11-12T10:00:00Z", "label": "contenuti-42 (abc1234)",
//!   "files": { "content/syllabus.json": "…", "books/fisica/…/01-x.md": "…", … } }
//! ```
//!
//! L'importazione scrive i file nel mirror locale (come una sincronizzazione) e toglie
//! quelli di `content/` e `books/` che il pacchetto non contiene più. I progressi
//! (`progress/`) non vengono mai toccati.

use crate::content::Content;
use crate::github::git_blob_sha;
use crate::store::Store;
use crate::vfs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;

pub const FORMAT: &str = "tremendous-preparator-contenuti";
/// Formato dei pacchetti creati dalle prime versioni, ancora accettato.
const FORMAT_OLD: &str = "semestre-aperto-contenuti";
/// Nome proposto per il file del pacchetto (se ne accettano anche altri, `.json.gz`).
pub const FILE_NAME: &str = "contenuti.json.gz";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackInfo {
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub files: usize,
    #[serde(default)]
    pub questions: usize,
    #[serde(default)]
    pub flashcards: usize,
    /// quando è stato importato (solo nel file locale `pack_info.json`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub imported: String,
}

#[derive(Serialize, Deserialize)]
struct Pack {
    format: String,
    version: u32,
    #[serde(default)]
    created: String,
    #[serde(default)]
    label: String,
    files: BTreeMap<String, String>,
}

/// Percorsi che fanno parte di un pacchetto: contenuti JSON, figure di quiz e flashcard
/// (`content/figure/*.svg`) e libri (testo, formule e figure).
pub fn in_pack(path: &str) -> bool {
    crate::store::safe_rel(path)
        && ((path.starts_with("content/") && path.ends_with(".json"))
            || (path.starts_with("content/figure/") && path.ends_with(".svg"))
            || crate::formulario::unit_of_path(path).is_some()
            || (path.starts_with("books/") && (path.ends_with(".md") || path.ends_with(".svg"))))
}

fn has_symlink_component(root: &Path, rel: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut cur = root.to_path_buf();
        for seg in rel.split('/') {
            cur.push(seg);
            if std::fs::symlink_metadata(&cur).is_ok_and(|m| m.file_type().is_symlink()) {
                return true;
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (root, rel);
    false
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
    for p in vfs::walk_files(dir) {
        if let Ok(rel) = p.strip_prefix(base) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            if in_pack(&rel) && !has_symlink_component(base, &rel) {
                out.push(rel);
            }
        }
    }
}

/// Crea il pacchetto dal checkout del repository (`root` = cartella con content/ e books/).
pub fn build(root: &Path, label: &str) -> Result<(Vec<u8>, PackInfo), String> {
    let mut paths = Vec::new();
    walk(&root.join("content"), root, &mut paths);
    walk(&root.join("books"), root, &mut paths);
    paths.sort();
    let mut files = BTreeMap::new();
    for p in paths {
        let t = vfs::read_to_string(&root.join(&p)).map_err(|e| format!("{p}: {e}"))?;
        files.insert(p, t);
    }
    let pack = Pack {
        format: FORMAT.into(),
        version: 1,
        created: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        label: label.into(),
        files,
    };
    let info = check(&pack)?;
    let json = serde_json::to_vec(&pack).map_err(|e| e.to_string())?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gz.write_all(&json).map_err(|e| e.to_string())?;
    Ok((gz.finish().map_err(|e| e.to_string())?, info))
}

/// Cosa mettere in un pacchetto esportato dall'app (foglio «Esporta il pacchetto»).
#[derive(Debug, Clone)]
pub struct PackFilter {
    /// gruppi di fonti delle domande da togliere (`Question::source_group`)
    pub off_sources: Vec<String>,
    pub books: bool,
    pub cards: bool,
    pub tools: bool,
}

impl Default for PackFilter {
    fn default() -> Self {
        PackFilter { off_sources: Vec::new(), books: true, cards: true, tools: true }
    }
}

/// File del pacchetto filtrato, già pronti (senza comprimere): domande delle sole fonti scelte,
/// libri, flashcard e strumenti a scelta. Senza libri spariscono anche `content/books.json` e i
/// rimandi `ref` (restano solo le figure dei libri usate da domande e flashcard); le prove
/// ufficiali del syllabus rimaste senza domande vengono tolte.
pub fn filtered_files(root: &Path, f: &PackFilter) -> Result<BTreeMap<String, String>, String> {
    use serde_json::Value;
    let mut paths = Vec::new();
    walk(&root.join("content"), root, &mut paths);
    walk(&root.join("books"), root, &mut paths);
    paths.sort();
    let mut files = BTreeMap::new();
    let mut ids: Vec<String> = Vec::new();
    let mut figures: std::collections::BTreeSet<String> = Default::default();
    let mut book_files: Vec<String> = Vec::new();
    let strip_ref = |v: &mut Value| {
        if let Some(o) = v.as_object_mut() {
            o.remove("ref");
        }
    };
    for p in paths {
        if p.starts_with("books/") {
            book_files.push(p);
            continue;
        }
        if (p.starts_with("content/flashcards/") && !f.cards)
            || (p.starts_with("content/tools/") && !f.tools)
            || (p == "content/books.json" && !f.books)
        {
            continue;
        }
        let text = vfs::read_to_string(&root.join(&p)).map_err(|e| format!("{p}: {e}"))?;
        let is_q = p.starts_with("content/questions/");
        let is_c = p.starts_with("content/flashcards/");
        if !(is_q || is_c) {
            files.insert(p, text);
            continue;
        }
        let mut v: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            // un file illeggibile resta com'è: lo segnala chi lo importa
            Err(_) => {
                files.insert(p, text);
                continue;
            }
        };
        let key = if is_q { "questions" } else { "cards" };
        let Some(list) = v.get_mut(key).and_then(|x| x.as_array_mut()) else {
            files.insert(p, text);
            continue;
        };
        if is_q && !f.off_sources.is_empty() {
            list.retain(|q| {
                serde_json::from_value::<crate::model::Question>(q.clone())
                    .map(|q| !f.off_sources.contains(&q.source_group()))
                    .unwrap_or(true)
            });
        }
        for item in list.iter_mut() {
            if let Some(id) = item.get("id").and_then(|x| x.as_str()) {
                if is_q {
                    ids.push(id.to_string());
                }
            }
            for k in ["figure", "back_figure"] {
                if let Some(fig) = item.get(k).and_then(|x| x.as_str()) {
                    figures.insert(fig.to_string());
                }
            }
            if !f.books {
                strip_ref(item);
            }
        }
        if list.is_empty() {
            continue;
        }
        files.insert(p, serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n");
    }
    for p in book_files {
        if f.books || figures.contains(&p) {
            let t = vfs::read_to_string(&root.join(&p)).map_err(|e| format!("{p}: {e}"))?;
            files.insert(p, t);
        }
    }
    // prove ufficiali senza più domande (`<materia>-<tag>-…`)
    if let Some(t) = files.get_mut("content/syllabus.json") {
        if let Ok(mut syl) = serde_json::from_str::<Value>(t) {
            if let Some(off) = syl.get_mut("official").and_then(|x| x.as_array_mut()) {
                let before = off.len();
                off.retain(|o| {
                    let tag = o.get("tag").and_then(|x| x.as_str()).unwrap_or("");
                    let mid = format!("-{tag}-");
                    ids.iter().any(|id| id.contains(&mid))
                });
                if off.len() != before {
                    *t = serde_json::to_string_pretty(&syl).map_err(|e| e.to_string())? + "\n";
                }
            }
        }
    }
    Ok(files)
}

/// Pacchetto filtrato (vedi [`filtered_files`]), compresso al livello dato (0–9).
pub fn build_filtered(root: &Path, label: &str, f: &PackFilter, level: u32) -> Result<(Vec<u8>, PackInfo), String> {
    let files = filtered_files(root, f)?;
    let pack = Pack {
        format: FORMAT.into(),
        version: 1,
        created: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        label: label.into(),
        files,
    };
    let info = check(&pack)?;
    let json = serde_json::to_vec(&pack).map_err(|e| e.to_string())?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(level.min(9)));
    gz.write_all(&json).map_err(|e| e.to_string())?;
    Ok((gz.finish().map_err(|e| e.to_string())?, info))
}

/// Pacchetto non compresso con i file dati (per il ripristino da backup: passa da [`import`]).
pub(crate) fn raw(label: &str, files: BTreeMap<String, String>) -> Vec<u8> {
    let pack = Pack {
        format: FORMAT.into(),
        version: 1,
        created: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        label: label.into(),
        files,
    };
    serde_json::to_vec(&pack).unwrap_or_default()
}

const ROVINATO: &str = "il file è rovinato o incompleto: scaricalo di nuovo";
const MAX_PACK_JSON: usize = 128 << 20;
pub const MAX_PACK_FILES: usize = 4_096;

fn parse(bytes: &[u8]) -> Result<Pack, String> {
    let mut json = Vec::new();
    if bytes.starts_with(&[0x1f, 0x8b]) {
        flate2::read::GzDecoder::new(bytes)
            .take((MAX_PACK_JSON + 1) as u64)
            .read_to_end(&mut json)
            .map_err(|_| ROVINATO.to_string())?;
        if json.len() > MAX_PACK_JSON {
            return Err("pacchetto troppo grande".into());
        }
    } else {
        if bytes.len() > MAX_PACK_JSON {
            return Err("pacchetto troppo grande".into());
        }
        json = bytes.to_vec();
    }
    let pack: Pack = serde_json::from_slice(&json).map_err(|e| {
        if e.is_eof() {
            ROVINATO.to_string()
        } else {
            "non è un pacchetto contenuti di Tremendous Preparator".to_string()
        }
    })?;
    if pack.format != FORMAT && pack.format != FORMAT_OLD {
        return Err("non è un pacchetto contenuti di Tremendous Preparator".into());
    }
    if pack.version > 1 {
        return Err("pacchetto creato per una versione più recente dell'app: aggiornala".into());
    }
    Ok(pack)
}

/// Controlla che il pacchetto sia utilizzabile e ne riassume il contenuto.
fn check(pack: &Pack) -> Result<PackInfo, String> {
    if pack.files.len() > MAX_PACK_FILES {
        return Err(format!("pacchetto con troppi file (massimo {MAX_PACK_FILES})"));
    }
    if let Some(bad) = pack.files.keys().find(|p| !in_pack(p)) {
        return Err(format!("percorso non ammesso nel pacchetto: {bad}"));
    }
    let content = Content::from_files(
        pack.files.iter().filter(|(p, _)| p.starts_with("content/")).map(|(p, t)| (p.as_str(), t.as_str())),
    );
    if content.syllabus.is_none() {
        return Err("pacchetto incompleto: manca content/syllabus.json".into());
    }
    if content.questions.is_empty() {
        return Err("pacchetto senza domande".into());
    }
    Ok(PackInfo {
        created: pack.created.clone(),
        label: pack.label.clone(),
        files: pack.files.len(),
        questions: content.questions.len(),
        flashcards: content.cards.len(),
        imported: String::new(),
    })
}

/// Legge solo le informazioni del pacchetto (senza importarlo).
pub fn inspect(bytes: &[u8]) -> Result<PackInfo, String> {
    check(&parse(bytes)?)
}

/// Esame a cui appartiene il pacchetto: (identificativo, nome) dal suo `content/syllabus.json`.
pub fn exam_of(bytes: &[u8]) -> Result<(String, String), String> {
    let pack = parse(bytes)?;
    let t = pack.files.get("content/syllabus.json").ok_or("pacchetto incompleto: manca content/syllabus.json")?;
    let syl: crate::model::Syllabus =
        serde_json::from_str(t).map_err(|e| format!("content/syllabus.json non valido: {e}"))?;
    Ok((crate::exams::exam_id(&syl), syl.title))
}

/// Importa il pacchetto nel mirror locale sostituendo i contenuti: i file che il pacchetto
/// non ha più vengono tolti. I progressi non vengono toccati.
pub fn import(store: &Store, bytes: &[u8]) -> Result<PackInfo, String> {
    import_with(store, bytes, true)
}

/// Come [`import`], ma aggiunge e aggiorna soltanto: i file già presenti che il pacchetto non
/// contiene restano (per aggiungere materiale a un esame senza rigenerarne il pacchetto).
pub fn import_merge(store: &Store, bytes: &[u8]) -> Result<PackInfo, String> {
    import_with(store, bytes, false)
}

fn import_with(store: &Store, bytes: &[u8], replace: bool) -> Result<PackInfo, String> {
    let pack = parse(bytes)?;
    let mut info = check(&pack)?;
    let mut idx = store.index();
    // prima si scrivono tutti i file nuovi: se una scrittura fallisce a metà i vecchi restano
    for (p, t) in &pack.files {
        let bytes = t.as_bytes();
        let sha = git_blob_sha(bytes);
        let same = idx.files.get(p) == Some(&sha) && store.mirror_path(p).is_some_and(|f| vfs::exists(&f));
        if !same {
            store.write_mirror(p, bytes).map_err(|e| format!("{p}: {e}"))?;
            idx.files.insert(p.clone(), sha);
        }
    }
    if replace {
        // via i contenuti che il pacchetto non ha più (come farebbe la sincronizzazione)
        let stale: Vec<String> =
            idx.files.keys().filter(|p| in_pack(p) && !pack.files.contains_key(*p)).cloned().collect();
        for p in stale {
            store.remove_mirror(&p);
            idx.files.remove(&p);
        }
        let mut on_disk = Vec::new();
        let mirror = store.root.join("mirror");
        walk(&mirror.join("content"), &mirror, &mut on_disk);
        walk(&mirror.join("books"), &mirror, &mut on_disk);
        for p in on_disk.iter().filter(|p| !pack.files.contains_key(*p)) {
            store.remove_mirror(p);
        }
    }
    idx.synced_once = true;
    store.save_index(&idx).map_err(|e| e.to_string())?;
    info.imported = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let _ = vfs::write(&store.root.join("pack_info.json"), &serde_json::to_vec_pretty(&info).unwrap_or_default());
    Ok(info)
}

/// Impronta dei contenuti nel mirror (libri, quiz, flashcard): uguale su due dispositivi
/// che hanno gli stessi file, comunque ci siano arrivati (pacchetto, GitHub, altro dispositivo).
/// Non è un controllo di sicurezza (i file hanno già il loro SHA): resta SHA-1 perché i
/// dispositivi se la scambiano e le versioni precedenti la calcolano così.
pub fn content_version(store: &Store) -> String {
    let idx = store.index();
    let mut h = sha1_smol::Sha1::new();
    for (p, sha) in idx.files.iter().filter(|(p, _)| in_pack(p)) {
        h.update(p.as_bytes());
        h.update(b"\0");
        h.update(sha.as_bytes());
        h.update(b"\n");
    }
    h.digest().to_string()
}

/// Ultimo pacchetto importato, se c'è.
pub fn last_import(store: &Store) -> Option<PackInfo> {
    let t = vfs::read_to_string(&store.root.join("pack_info.json")).ok()?;
    serde_json::from_str(&t).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/esempio");
        let (gz, info) = build(&repo, "test").unwrap();
        assert!(info.questions > 0 && info.files > 0);
        let dir = std::env::temp_dir().join(format!("prep-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir).unwrap();
        store.write_mirror("content/vecchio.json", b"{}").unwrap();
        store.write_mirror("progress/sessions/x.json", b"{}").unwrap();
        let got = import(&store, &gz).unwrap();
        assert_eq!(got.questions, info.questions);
        assert!(store.mirror_path("content/syllabus.json").unwrap().exists());
        assert!(!store.mirror_path("content/vecchio.json").unwrap().exists());
        assert!(store.mirror_path("progress/sessions/x.json").unwrap().exists());
        assert!(store.index().synced_once);
        assert_eq!(last_import(&store).unwrap().label, "test");
        assert!(inspect(b"{\"format\":\"altro\",\"version\":1,\"files\":{}}").is_err());
        assert!(!exam_of(&gz).unwrap().0.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("prep-packf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// un esame piccolo con due fonti, una prova ufficiale, libro con figura, flashcard, strumento
    fn sample(dir: &Path) {
        let w = |p: &str, t: &str| {
            let f = dir.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, t).unwrap();
        };
        w(
            "content/syllabus.json",
            r#"{"schema":1,"id":"t","title":"T","official":[{"tag":"e25","label":"Prova"}],
            "subjects":[{"id":"bio","name":"Bio","units":[{"id":"bio-u1","n":1,"name":"U","cfu":1.0,"topics":[{"id":"bio-u1-t1","name":"T"}]}]}]}"#,
        );
        w(
            "content/questions/a.json",
            r#"{"schema":1,"questions":[
            {"id":"bio-ed-1","type":"fill","text":"x","answers":["a"],"topic":"bio-u1-t1","explanation":"e","source":"EdiSES 1",
             "ref":{"book":"bk","file":"01.md","section":"1"},"figure":"books/bio/bk/fig1.svg"},
            {"id":"bio-tb-1","type":"fill","text":"y","answers":["b"],"topic":"bio-u1-t1","explanation":"e","source":"Testbusters 2"}]}"#,
        );
        w(
            "content/questions/off.json",
            r#"{"schema":1,"questions":[
            {"id":"bio-e25-01","type":"fill","text":"z","answers":["c"],"topic":"bio-u1-t1","explanation":"e","source":"esame 2025"}]}"#,
        );
        w(
            "content/flashcards/c.json",
            r#"{"schema":1,"cards":[{"id":"c1","topic":"bio-u1-t1","front":"f","back":"b"}]}"#,
        );
        w("content/tools/t.json", r#"{"id":"t","title":"T","kind":"list","sections":[]}"#);
        w("content/books.json", r#"{"schema":1,"books":[]}"#);
        w("books/bio/bk/01.md", "# 1 Capitolo\n<!-- p. 1 -->\ntesto");
        w("books/bio/bk/fig1.svg", "<svg/>");
        w("books/bio/bk/fig2.svg", "<svg/>");
    }

    #[test]
    fn filtered_everything_equals_full() {
        let d = tmp("all");
        sample(&d);
        let f = filtered_files(&d, &PackFilter::default()).unwrap();
        assert_eq!(f.len(), 9);
        let (_, a) = build(&d, "x").unwrap();
        let (_, b) = build_filtered(&d, "x", &PackFilter::default(), 1).unwrap();
        assert_eq!((a.questions, a.flashcards, a.files), (b.questions, b.flashcards, b.files));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn filtered_sources_and_parts() {
        let d = tmp("some");
        sample(&d);
        let flt = PackFilter {
            off_sources: vec!["Prove d'esame".into(), "Testbusters".into()],
            books: false,
            cards: false,
            tools: false,
        };
        let (gz, info) = build_filtered(&d, "x", &flt, 6).unwrap();
        assert_eq!((info.questions, info.flashcards), (1, 0));
        let pack = parse(&gz).unwrap();
        let keys: Vec<&str> = pack.files.keys().map(|k| k.as_str()).collect();
        // la figura usata resta, il resto del libro no; niente books.json, flashcard, strumenti, prova
        assert_eq!(keys, vec!["books/bio/bk/fig1.svg", "content/questions/a.json", "content/syllabus.json"]);
        let q = &pack.files["content/questions/a.json"];
        assert!(!q.contains("\"ref\"") && q.contains("bio-ed-1") && !q.contains("bio-tb-1"));
        assert!(!pack.files["content/syllabus.json"].contains("e25"), "prova ufficiale senza domande tolta");
        // importabile e coerente
        let st = Store::open(tmp("imp")).unwrap();
        let got = import(&st, &gz).unwrap();
        assert_eq!(got.questions, 1);
        // senza nessuna domanda: errore chiaro
        let none =
            PackFilter { off_sources: vec!["EdiSES".into(), "Testbusters".into(), "Prove d'esame".into()], ..flt };
        assert!(build_filtered(&d, "x", &none, 1).unwrap_err().contains("senza domande"));
        // import con replace=true: un pacchetto corrotto/invalido non elimina i vecchi file
        assert!(import(&st, b"non-gzip").is_err());
        assert!(st.mirror_path("content/syllabus.json").is_some_and(|p| vfs::exists(&p)));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&st.root);
    }
}
