//! Gestione dei contenuti di un esame file per file, senza rigenerare il pacchetto: si
//! aggiungono o sostituiscono singoli file di quiz, flashcard, libri e definizione
//! dell'esame, si tolgono, si elencano e si esporta tutto come pacchetto.
//!
//! I file stanno nel mirror dell'esame (`<esame>/mirror/content/…` e `…/books/…`), come quelli
//! di un pacchetto importato; l'indice del mirror tiene l'impronta di ognuno, così anche gli
//! altri dispositivi vedono che i contenuti sono cambiati.

use crate::content::Content;
use crate::model::{Book, BookCatalog, Chapter};
use crate::store::{blob_sha, Store};
use crate::vfs;
use serde_json::Value;

/// Libro in cui finiscono i capitoli importati da soli.
pub const IMPORTED_BOOK: &str = "importati";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// definizione dell'esame (`content/syllabus.json`)
    Exam,
    Questions,
    Cards,
    /// catalogo dei libri (`content/books.json`)
    Books,
    /// capitolo di un libro (Markdown)
    Chapter,
    /// figura SVG dei libri
    Figure,
    /// pacchetto intero (`.json.gz`)
    Pack,
    /// strumento della materia (`content/tools/<id>.json`)
    Tool,
    /// formulario di un'unità (`content/formulari/<id unità>.md`)
    Formula,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Exam => "Esame",
            Kind::Questions => "Quiz",
            Kind::Cards => "Flashcard",
            Kind::Books => "Catalogo dei libri",
            Kind::Chapter => "Capitolo",
            Kind::Figure => "Figura",
            Kind::Pack => "Pacchetto",
            Kind::Tool => "Strumento",
            Kind::Formula => "Formulario",
        }
    }
}

/// Un file dei contenuti, per l'elenco nella pagina «Contenuti».
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub path: String,
    pub kind: Kind,
    /// nome leggibile (titolo del capitolo, nome del file…)
    pub name: String,
    /// riassunto: «120 domande», «3 materie»…
    pub info: String,
}

/// Riconosce il tipo di un file dal nome e dal contenuto.
pub fn classify(name: &str, bytes: &[u8]) -> Result<Kind, String> {
    let lower = name.to_lowercase();
    if bytes.starts_with(&[0x1f, 0x8b]) || lower.ends_with(".json.gz") {
        return Ok(Kind::Pack);
    }
    let base = lower.rsplit(['/', '\\']).next().unwrap_or(&lower);
    if lower.ends_with(".md") && base.starts_with("formulario") {
        return Ok(Kind::Formula);
    }
    if lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".txt") {
        return Ok(Kind::Chapter);
    }
    if lower.ends_with(".svg") {
        return Ok(Kind::Figure);
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|_| {
        "formato non riconosciuto: servono file .json (quiz, flashcard, libri, esame), .md, .svg o un pacchetto .json.gz"
            .to_string()
    })?;
    if v.get("format").is_some() && v.get("files").is_some() {
        return Ok(Kind::Pack);
    }
    if v.get("kind").is_some() && v.get("title").is_some() {
        Ok(Kind::Tool)
    } else if v.get("subjects").is_some() {
        Ok(Kind::Exam)
    } else if v.get("questions").is_some() {
        Ok(Kind::Questions)
    } else if v.get("cards").is_some() {
        Ok(Kind::Cards)
    } else if v.get("books").is_some() {
        Ok(Kind::Books)
    } else {
        Err("file JSON non riconosciuto: deve contenere \"questions\", \"cards\", \"books\", \"subjects\" o essere uno strumento (\"kind\")".into())
    }
}

/// Nome di file sicuro: minuscole, cifre e trattini, con l'estensione indicata.
fn file_name(name: &str, ext: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = base.split('.').next().unwrap_or(base);
    format!("{}.{ext}", crate::exams::slug(stem))
}

/// Nome di un'unità dell'esame installato (per i formulari).
fn unit_name(store: &Store, unit: &str) -> Option<String> {
    let files = files_of(store);
    let (_, t) = files.iter().find(|(p, _)| p == "content/syllabus.json")?;
    let s: crate::model::Syllabus = serde_json::from_str(t).ok()?;
    s.subjects.iter().flat_map(|x| &x.units).find(|u| u.id == unit).map(|u| u.name.clone())
}

/// Titolo di un capitolo: il primo titolo Markdown, altrimenti il nome del file.
fn chapter_title(text: &str, name: &str) -> String {
    text.lines()
        .find_map(|l| l.trim_start().strip_prefix('#').map(|t| t.trim_start_matches('#').trim().to_string()))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| {
            name.rsplit(['/', '\\']).next().unwrap_or(name).split('.').next().unwrap_or(name).to_string()
        })
}

/// Una figura citata da un capitolo con `![didascalia](percorso.svg)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Figure {
    pub alt: String,
    pub path: String,
    /// il file SVG c'è
    pub present: bool,
}

/// Figure citate nel testo di un capitolo: (didascalia, percorso; vuoto se non ancora assegnato).
pub fn figure_refs(md: &str) -> Vec<(String, String)> {
    md.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("![")?;
            let (alt, after) = rest.split_once("](")?;
            let src = after.split(')').next().unwrap_or("").trim();
            Some((alt.trim().to_string(), src.to_string()))
        })
        .collect()
}

/// Dà un percorso a ogni figura del capitolo `chapter` che non ne ha uno SVG valido: accanto al
/// capitolo, `…/fig/<capitolo>-<n>.svg`. Così l'SVG che si aggiunge dopo finisce al posto giusto.
pub fn assign_figures(md: &str, chapter: &str) -> String {
    let (dir, file) = chapter.rsplit_once('/').unwrap_or(("books", chapter));
    let stem = file.trim_end_matches(".md");
    let mut n = 0;
    let mut out: Vec<String> = Vec::new();
    for line in md.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("![") {
            if let Some((alt, after)) = rest.split_once("](") {
                n += 1;
                let src = after.split(')').next().unwrap_or("").trim();
                let ok = src.starts_with("books/") && src.ends_with(".svg") && crate::pack::in_pack(src);
                if !ok {
                    out.push(format!("![{}]({dir}/fig/{stem}-{n}.svg)", alt.trim()));
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    let mut s = out.join("\n");
    if md.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Le figure di un capitolo, con quelle mancanti.
pub fn chapter_figures(store: &Store, chapter: &str) -> Vec<Figure> {
    let md = store.read_mirror(chapter).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    figure_refs(&md)
        .into_iter()
        .filter(|(_, p)| !p.is_empty())
        .map(|(alt, path)| {
            let present = store.read_mirror(&path).is_some();
            Figure { alt, path, present }
        })
        .collect()
}

/// Verifica che un SVG non contenga riferimenti esterni (`<image>`/`<feImage>` con `href` o
/// `xlink:href` diverso da `data:` o `#…`) che farebbero leggere file locali al renderer `usvg`.
pub fn safe_svg(bytes: &[u8]) -> bool {
    const MAX_SVG_BYTES: usize = 8 << 20;
    if bytes.is_empty() || bytes.len() > MAX_SVG_BYTES {
        return false;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let Ok(doc) = roxmltree::Document::parse(text) else {
        return false;
    };
    for node in doc.descendants().filter(|n| n.is_element()) {
        let tag = node.tag_name().name();
        if tag.eq_ignore_ascii_case("image") || tag.eq_ignore_ascii_case("feImage") {
            for attr in node.attributes() {
                if attr.name().eq_ignore_ascii_case("href") {
                    let v = attr.value().trim();
                    let lower = v.to_ascii_lowercase();
                    if !v.is_empty() && !lower.starts_with("data:") && !v.starts_with('#') {
                        return false;
                    }
                }
            }
        }
    }
    true
}

fn check_svg_bytes(bytes: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "la figura non è testo SVG".to_string())?;
    if !text.contains("<svg") {
        return Err("non è un'immagine SVG (manca <svg …>)".into());
    }
    if !safe_svg(bytes) {
        return Err("SVG non ammesso (riferimenti esterni o XML non valido)".into());
    }
    Ok(())
}

/// Salva la figura SVG `bytes` al percorso `path` citato da un capitolo.
pub fn add_figure(store: &Store, path: &str, bytes: &[u8]) -> Result<(), String> {
    if !(crate::pack::in_pack(path) && path.ends_with(".svg")) {
        return Err(format!("percorso non ammesso: {path}"));
    }
    check_svg_bytes(bytes)?;
    write(store, path, bytes)
}

fn files_of(store: &Store) -> Vec<(String, String)> {
    let mirror = store.root.join("mirror");
    let mut out = Vec::new();
    for dir in ["content", "books"] {
        for p in vfs::walk_files(&mirror.join(dir)) {
            if let Ok(rel) = p.strip_prefix(&mirror) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if crate::pack::in_pack(&rel) {
                    out.push((rel, vfs::read_to_string(&p).unwrap_or_default()));
                }
            }
        }
    }
    out.sort();
    out
}

fn write(store: &Store, path: &str, bytes: &[u8]) -> Result<(), String> {
    store.write_mirror(path, bytes).map_err(|e| format!("{path}: {e}"))?;
    let mut idx = store.index();
    idx.files.insert(path.to_string(), blob_sha(bytes));
    idx.synced_once = true;
    store.save_index(&idx).map_err(|e| e.to_string())
}

fn catalog(store: &Store) -> BookCatalog {
    store
        .mirror_path("content/books.json")
        .and_then(|p| vfs::read_to_string(&p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(BookCatalog { schema: 1, books: Vec::new() })
}

/// Esito di un'aggiunta: dove è finito il file e un riassunto da mostrare.
#[derive(Debug, Clone)]
pub struct Added {
    pub path: String,
    pub kind: Kind,
    pub summary: String,
    /// avvisi dei contenuti dopo l'aggiunta (argomenti sconosciuti, id doppi…)
    pub warnings: Vec<String>,
}

/// Aggiunge (o sostituisce, se ha lo stesso nome) un singolo file ai contenuti dell'esame.
/// I capitoli Markdown vanno nel libro «Materiale importato» della materia `subject`.
/// Un pacchetto intero va importato con [`crate::pack::import_merge`].
pub fn add_file(store: &Store, name: &str, bytes: &[u8], subject: &str) -> Result<Added, String> {
    let kind = classify(name, bytes)?;
    std::str::from_utf8(bytes).map_err(|_| "il file non è testo UTF-8".to_string())?;
    let path = match kind {
        Kind::Pack => return Err("questo è un pacchetto intero: importalo come pacchetto".into()),
        Kind::Exam => "content/syllabus.json".to_string(),
        Kind::Books => "content/books.json".to_string(),
        Kind::Questions => format!("content/questions/{}", file_name(name, "json")),
        Kind::Cards => format!("content/flashcards/{}", file_name(name, "json")),
        Kind::Chapter => format!("books/{IMPORTED_BOOK}/{}", file_name(name, "md")),
        // «formulario-fis-u2.md» → content/formulari/fis-u2.md, se l'unità c'è
        Kind::Formula => {
            let stem = file_name(name, "md");
            let unit = stem.trim_end_matches(".md").trim_start_matches("formulario").trim_start_matches('-');
            if unit_name(store, unit).is_none() {
                return Err(format!(
                    "formulario: chiama il file formulario-<id unità>.md (es. formulario-fis-u2.md); «{unit}» non è un'unità dell'esame"
                ));
            }
            crate::formulario::path(unit)
        }
        // lo strumento prende il nome dal suo id: stesso id, stesso file (si sostituisce)
        Kind::Tool => {
            let t: crate::tools::Tool =
                serde_json::from_slice(bytes).map_err(|e| format!("strumento non valido: {e}"))?;
            format!("content/tools/{}", file_name(&t.id, "json"))
        }
        // una figura con lo stesso nome di una citata da un capitolo, una domanda o una flashcard
        // va proprio lì (in books/*.svg o content/figure/*.svg)
        Kind::Figure => {
            let want = file_name(name, "svg");
            let files = files_of(store);
            files
                .iter()
                .filter(|(p, _)| p.ends_with(".md"))
                .flat_map(|(_, t)| figure_refs(t))
                .map(|(_, p)| p)
                .chain(item_figure_refs(&files).into_keys())
                .find(|p| {
                    crate::pack::in_pack(p)
                        && p.ends_with(".svg")
                        && p.rsplit('/').next().is_some_and(|f| f == want || f == name)
                })
                .unwrap_or_else(|| format!("books/{IMPORTED_BOOK}/fig/{want}"))
        }
    };
    // le figure di un capitolo ricevono i loro percorsi
    let assigned;
    let bytes = if kind == Kind::Chapter {
        assigned = assign_figures(std::str::from_utf8(bytes).unwrap_or_default(), &path);
        assigned.as_bytes()
    } else {
        bytes
    };
    let text = std::str::from_utf8(bytes).map_err(|_| "il file non è testo UTF-8".to_string())?;
    // il file deve essere leggibile prima di sostituire quello che c'è
    let mut files = files_of(store);
    files.retain(|(p, _)| *p != path);
    let summary = match kind {
        Kind::Exam => {
            let s: crate::model::Syllabus =
                serde_json::from_str(text).map_err(|e| format!("definizione dell'esame non valida: {e}"))?;
            format!("esame «{}»: {} materie", s.title, s.subjects.len())
        }
        Kind::Questions => {
            let f: crate::model::QuestionFile =
                serde_json::from_str(text).map_err(|e| format!("file di quiz non valido: {e}"))?;
            format!("{} domande", f.questions.len())
        }
        Kind::Cards => {
            let f: crate::model::FlashcardFile =
                serde_json::from_str(text).map_err(|e| format!("file di flashcard non valido: {e}"))?;
            format!("{} flashcard", f.cards.len())
        }
        Kind::Books => {
            let c: BookCatalog =
                serde_json::from_str(text).map_err(|e| format!("catalogo dei libri non valido: {e}"))?;
            format!("{} libri", c.books.len())
        }
        Kind::Chapter => {
            let figs = figure_refs(text).len();
            if figs > 0 {
                format!("capitolo «{}», {figs} figure", chapter_title(text, name))
            } else {
                format!("capitolo «{}»", chapter_title(text, name))
            }
        }
        Kind::Figure => {
            check_svg_bytes(bytes)?;
            "figura".to_string()
        }
        Kind::Formula => {
            let unit = crate::formulario::unit_of_path(&path).unwrap_or_default();
            format!("formulario di «{}»", unit_name(store, unit).unwrap_or_default())
        }
        Kind::Tool => {
            let t: crate::tools::Tool = serde_json::from_str(text).map_err(|e| format!("strumento non valido: {e}"))?;
            let p = t.problems();
            if let Some(e) = p.first() {
                return Err(e.clone());
            }
            format!("strumento «{}»", t.title)
        }
        Kind::Pack => unreachable!(),
    };
    files.push((path.clone(), text.to_string()));
    // un capitolo da solo entra nel libro «Materiale importato» della materia scelta
    let mut book_json = None;
    if kind == Kind::Chapter {
        let mut cat = catalog(store);
        let book = match cat.books.iter().position(|b| b.id == IMPORTED_BOOK) {
            Some(i) => &mut cat.books[i],
            None => {
                cat.books.push(Book {
                    id: IMPORTED_BOOK.into(),
                    subject: subject.to_string(),
                    title: "Materiale importato".into(),
                    author: String::new(),
                    chapters: Vec::new(),
                });
                cat.books.last_mut().expect("appena aggiunto")
            }
        };
        let title = chapter_title(text, name);
        match book.chapters.iter_mut().find(|c| c.file == path) {
            Some(c) => c.title = title,
            None => book.chapters.push(Chapter { file: path.clone(), title, topics: Vec::new(), sections: Vec::new() }),
        }
        let j = serde_json::to_string_pretty(&cat).map_err(|e| e.to_string())?;
        files.retain(|(p, _)| p != "content/books.json");
        files.push(("content/books.json".into(), j.clone()));
        book_json = Some(j);
    }
    let content = Content::from_files(files.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    write(store, &path, bytes)?;
    if let Some(j) = book_json {
        write(store, "content/books.json", j.as_bytes())?;
    }
    Ok(Added { path, kind, summary, warnings: content.warnings })
}

/// Toglie un file dai contenuti (un capitolo importato esce anche dal suo libro).
pub fn remove_file(store: &Store, path: &str) -> Result<(), String> {
    if !crate::pack::in_pack(path) {
        return Err(format!("percorso non ammesso: {path}"));
    }
    store.remove_mirror(path);
    let mut idx = store.index();
    idx.files.remove(path);
    store.save_index(&idx).map_err(|e| e.to_string())?;
    if path.ends_with(".md") {
        let mut cat = catalog(store);
        let before: usize = cat.books.iter().map(|b| b.chapters.len()).sum();
        for b in &mut cat.books {
            b.chapters.retain(|c| c.file != path);
        }
        cat.books.retain(|b| !(b.id == IMPORTED_BOOK && b.chapters.is_empty()));
        if cat.books.iter().map(|b| b.chapters.len()).sum::<usize>() != before {
            let j = serde_json::to_string_pretty(&cat).map_err(|e| e.to_string())?;
            write(store, "content/books.json", j.as_bytes())?;
        }
    }
    Ok(())
}

/// Elenco dei file dei contenuti, con tipo e riassunto.
pub fn list(store: &Store) -> Vec<Entry> {
    use std::collections::{HashMap, HashSet};
    let files = files_of(store);
    let cat = files
        .iter()
        .find(|(p, _)| p == "content/books.json")
        .and_then(|(_, t)| serde_json::from_str::<BookCatalog>(t).ok())
        .unwrap_or_default();
    // una passata sola: quali file ci sono e quali figure usa ogni capitolo (prima per ogni
    // figura si rileggevano tutti i capitoli: con centinaia di figure l'apertura era lenta)
    let present: HashSet<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
    let chapter_of = |p: &str| cat.books.iter().flat_map(|b| &b.chapters).find(|c| c.file == p);
    let mut owner: HashMap<String, (String, String)> = HashMap::new();
    let mut refs_of: HashMap<&str, Vec<(String, String)>> = HashMap::new();
    for (p, t) in files.iter().filter(|(p, _)| p.ends_with(".md")) {
        let refs = figure_refs(t);
        for (alt, f) in &refs {
            owner.entry(f.clone()).or_insert_with(|| {
                let ch = chapter_of(p).map(|c| c.title.clone()).unwrap_or_else(|| chapter_title(t, p));
                (alt.clone(), ch)
            });
        }
        refs_of.insert(p.as_str(), refs);
    }
    let item_figs = item_figure_refs(&files);
    let syllabus = files
        .iter()
        .find(|(p, _)| p == "content/syllabus.json")
        .and_then(|(_, t)| serde_json::from_str::<crate::model::Syllabus>(t).ok());
    let unit_label = |id: &str| {
        syllabus
            .as_ref()
            .and_then(|s| s.subjects.iter().flat_map(|x| &x.units).find(|u| u.id == id))
            .map_or_else(|| format!("unità «{id}» (non nell'esame)"), |u| format!("Unità {} · {}", u.n, u.name))
    };
    let mut out: Vec<Entry> = files
        .iter()
        .map(|(path, text)| {
            let file = path.rsplit('/').next().unwrap_or(path).to_string();
            let (kind, name, info) = if path == "content/syllabus.json" {
                let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
                let title = v.get("title").and_then(|t| t.as_str()).unwrap_or("esame").to_string();
                let n = v.get("subjects").and_then(|a| a.as_array()).map(|a| a.len()).unwrap_or(0);
                (Kind::Exam, title, format!("{n} materie"))
            } else if path == "content/books.json" {
                (Kind::Books, file, format!("{} libri", cat.books.len()))
            } else if path.starts_with("content/questions/") {
                (Kind::Questions, file, format!("{} domande", count_items(text, "questions")))
            } else if path.starts_with("content/flashcards/") {
                (Kind::Cards, file, format!("{} flashcard", count_items(text, "cards")))
            } else if path.starts_with("content/tools/") {
                match serde_json::from_str::<crate::tools::Tool>(text) {
                    Ok(t) => (Kind::Tool, t.title.clone(), t.kind_label().to_string()),
                    Err(_) => (Kind::Tool, file, "non leggibile".into()),
                }
            } else if let Some(unit) = crate::formulario::unit_of_path(path) {
                let n = text.lines().filter(|l| l.starts_with("## ")).count();
                (Kind::Formula, unit_label(unit), format!("formulario · {n} argomenti"))
            } else if path.ends_with(".md") {
                let found = chapter_of(path).and_then(|c| {
                    cat.books
                        .iter()
                        .find(|b| b.chapters.iter().any(|x| x.file == c.file))
                        .map(|b| (b.title.clone(), c.title.clone()))
                });
                let refs = refs_of.get(path.as_str()).map(|v| v.as_slice()).unwrap_or(&[]);
                let missing = refs.iter().filter(|(_, p)| !present.contains(p.as_str())).count();
                let figs = match (refs.len(), missing) {
                    (0, _) => String::new(),
                    (n, 0) => format!(" · {n} figure"),
                    (n, m) => format!(" · {n} figure, {m} da aggiungere"),
                };
                match found {
                    Some((book, ch)) => (Kind::Chapter, ch, format!("{book}{figs}")),
                    None => (Kind::Chapter, file, format!("non collegato a un libro{figs}")),
                }
            } else if path.ends_with(".svg") {
                match owner.get(path.as_str()) {
                    Some((alt, ch)) => {
                        (Kind::Figure, if alt.is_empty() { file } else { alt.clone() }, format!("figura di «{ch}»"))
                    }
                    None => match item_figs.get(path.as_str()) {
                        Some(1) => (Kind::Figure, file, "figura di una domanda o flashcard".into()),
                        Some(n) => (Kind::Figure, file, format!("figura di {n} domande o flashcard")),
                        None => (Kind::Figure, file, "non usata da capitoli, quiz o flashcard".into()),
                    },
                }
            } else {
                (Kind::Books, file, String::new())
            };
            Entry { path: path.clone(), kind, name, info }
        })
        .collect();
    let rank = |k: Kind| match k {
        Kind::Exam => 0,
        Kind::Questions => 1,
        Kind::Cards => 2,
        Kind::Books => 3,
        Kind::Chapter => 4,
        Kind::Formula => 5,
        Kind::Figure => 6,
        Kind::Tool => 7,
        Kind::Pack => 8,
    };
    out.sort_by(|a, b| rank(a.kind).cmp(&rank(b.kind)).then(a.path.cmp(&b.path)));
    out
}

/// Quanti elementi ha l'elenco `key` di un file JSON, senza costruirne l'albero (i file delle
/// domande pesano diversi MB).
/// Figure citate da quiz e flashcard (`figure`, `back_figure`): percorso → quante domande o carte
/// la usano.
pub fn item_figure_refs(files: &[(String, String)]) -> std::collections::BTreeMap<String, usize> {
    let mut out = std::collections::BTreeMap::new();
    for (p, t) in files {
        let key = if p.starts_with("content/questions/") {
            "questions"
        } else if p.starts_with("content/flashcards/") {
            "cards"
        } else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(t) else { continue };
        for it in v.get(key).and_then(|a| a.as_array()).into_iter().flatten() {
            for f in ["figure", "back_figure"] {
                if let Some(s) = it.get(f).and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                    *out.entry(s.to_string()).or_insert(0) += 1;
                }
            }
        }
    }
    out
}

fn count_items(text: &str, key: &str) -> usize {
    use serde::de::IgnoredAny;
    #[derive(serde::Deserialize)]
    struct Items {
        #[serde(default)]
        questions: Vec<IgnoredAny>,
        #[serde(default)]
        cards: Vec<IgnoredAny>,
    }
    serde_json::from_str::<Items>(text)
        .map(|i| if key == "cards" { i.cards.len() } else { i.questions.len() })
        .unwrap_or(0)
}

/// Il pacchetto (`.json.gz`) con i contenuti attuali dell'esame.
pub fn export(store: &Store, label: &str) -> Result<Vec<u8>, String> {
    crate::pack::build(&store.root.join("mirror"), label).map(|(bytes, _)| bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn store(name: &str) -> (Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("prep-contents-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let st = Store::open(&dir).unwrap();
        // un esame di partenza: l'esempio del repository
        let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/esempio");
        let (gz, _) = crate::pack::build(&ex, "test").unwrap();
        crate::pack::import(&st, &gz).unwrap();
        (st, dir)
    }

    #[test]
    fn classifies_files() {
        assert_eq!(classify("a.json", br#"{"schema":1,"questions":[]}"#).unwrap(), Kind::Questions);
        assert_eq!(classify("a.json", br#"{"schema":1,"cards":[]}"#).unwrap(), Kind::Cards);
        assert_eq!(classify("a.json", br#"{"schema":1,"subjects":[]}"#).unwrap(), Kind::Exam);
        assert_eq!(classify("a.json", br#"{"schema":1,"books":[]}"#).unwrap(), Kind::Books);
        assert_eq!(classify("x.json.gz", &[0x1f, 0x8b, 0]).unwrap(), Kind::Pack);
        assert_eq!(classify("Cap 1.md", b"# Titolo").unwrap(), Kind::Chapter);
        assert_eq!(classify("t.json", br#"{"id":"x","title":"X","kind":"list","sections":[]}"#).unwrap(), Kind::Tool);
        assert!(classify("a.json", b"{\"altro\":1}").is_err());
        assert!(classify("a.pdf", b"%PDF").is_err());
        assert_eq!(classify("Formulario-sci-u1.md", b"## Moto").unwrap(), Kind::Formula);
        assert_eq!(classify("appunti/formulario.md", b"## Moto").unwrap(), Kind::Formula);
    }

    #[test]
    fn formulari_travel_in_the_pack_and_are_added_by_unit() {
        assert!(crate::pack::in_pack("content/formulari/sci-u1.md"));
        assert!(!crate::pack::in_pack("content/formulari/sci-u1.txt"));
        assert!(!crate::pack::in_pack("content/formulari/../../x.md"));
        assert!(!crate::pack::in_pack("content/formulari/a/b.md"));
        let (st, dir) = store("formulari");
        // quello dell'esempio arriva col pacchetto ed è elencato con l'unità
        let e = list(&st).into_iter().find(|e| e.kind == Kind::Formula).expect("formulario dell'esempio");
        assert_eq!(e.path, "content/formulari/sci-u1.md");
        assert_eq!((e.name.as_str(), e.info.as_str()), ("Unità 1 · Fisica di base", "formulario · 2 argomenti"));
        // aggiunto da solo: il nome dice l'unità
        let a = add_file(
            &st,
            "formulario-mat-u1.md",
            b"## Potenze

$$a^m a^n = a^{m+n}$$
",
            "mat",
        )
        .unwrap();
        assert_eq!((a.path.as_str(), a.kind), ("content/formulari/mat-u1.md", Kind::Formula));
        assert_eq!(a.summary, "formulario di «Aritmetica»");
        // un'unità che non c'è: non entra
        assert!(add_file(&st, "formulario-xyz-u9.md", b"## X", "mat")
            .unwrap_err()
            .contains("formulario-<id unità>.md"));
        assert!(add_file(&st, "formulario.md", b"## X", "mat").is_err());
        // esportato e reimportato resta
        let gz = export(&st, "prova").unwrap();
        let (st2, dir2) = store("formulari-2");
        crate::pack::import(&st2, &gz).unwrap();
        assert!(list(&st2).iter().any(|e| e.path == "content/formulari/mat-u1.md"));
        remove_file(&st, &a.path).unwrap();
        assert!(!list(&st).iter().any(|e| e.path == a.path));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    #[test]
    fn add_remove_list_export() {
        let (st, dir) = store("arle");
        let before = list(&st);
        assert!(before.iter().any(|e| e.kind == Kind::Exam));
        // quiz singolo: nuovo file, contato nell'elenco
        let q = br#"{"schema":1,"questions":[{"id":"x1","topic":"mat-u1-t1","type":"mcq","text":"?","options":["a","b","c","d","e"],"answer":0,"explanation":"."}]}"#;
        let a = add_file(&st, "Nuovi Quiz.json", q, "mat").unwrap();
        assert_eq!(a.path, "content/questions/nuovi-quiz.json");
        assert_eq!(a.summary, "1 domande");
        assert!(a.warnings.is_empty(), "{:?}", a.warnings);
        assert!(list(&st).iter().any(|e| e.path == a.path && e.info == "1 domande"));
        // file non valido: niente cambia
        assert!(add_file(&st, "rotto.json", br#"{"questions":5}"#, "mat").is_err());
        assert!(!list(&st).iter().any(|e| e.path.contains("rotto")));
        // capitolo da solo: va nel libro «Materiale importato»
        let c = add_file(&st, "Appunti di fisica.md", b"# Cinematica\n\nTesto.", "sci").unwrap();
        assert_eq!(c.path, "books/importati/appunti-di-fisica.md");
        let ch = list(&st).into_iter().find(|e| e.path == c.path).unwrap();
        assert_eq!((ch.name.as_str(), ch.info.as_str()), ("Cinematica", "Materiale importato"));
        // strumento: il file prende il nome dal suo id; uno con errori non entra
        let t = br#"{"id":"costanti-mie","title":"Costanti","kind":"list","sections":[{"title":"Fisica","items":[{"title":"g","value":"9,81 m/s2"}]}]}"#;
        let ta = add_file(&st, "qualsiasi nome.json", t, "mat").unwrap();
        assert_eq!(ta.path, "content/tools/costanti-mie.json");
        assert!(list(&st).iter().any(|e| e.kind == Kind::Tool && e.name == "Costanti" && e.info == "elenco"));
        let bad = br#"{"id":"c","title":"C","kind":"calc","inputs":[],"outputs":[{"label":"x","formula":"y+"}]}"#;
        assert!(add_file(&st, "c.json", bad, "mat").is_err());
        remove_file(&st, &ta.path).unwrap();
        // esportato: il pacchetto contiene i file aggiunti e si reimporta
        let gz = export(&st, "prova").unwrap();
        let info = crate::pack::inspect(&gz).unwrap();
        assert!(info.questions > 1);
        // tolti: il libro vuoto sparisce dal catalogo
        remove_file(&st, &c.path).unwrap();
        remove_file(&st, &a.path).unwrap();
        let after = list(&st);
        assert_eq!(after.len(), before.len() + 1, "resta solo books.json in più"); // catalogo creato
        assert!(!vfs::read_to_string(&st.mirror_path("content/books.json").unwrap()).unwrap().contains(IMPORTED_BOOK));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn figures_belong_to_their_chapter() {
        let (st, dir) = store("figure");
        let md = "# 2 Cinematica\n![Figura 2.1: grafico s-t]()\ntesto\n![Figura 2.2](books/x/fig/a.svg)\n";
        let a = add_file(&st, "cinematica.md", md.as_bytes(), "fis").unwrap();
        assert!(a.summary.contains("2 figure"));
        let figs = chapter_figures(&st, &a.path);
        assert_eq!(figs[0].path, "books/importati/fig/cinematica-1.svg");
        assert_eq!(figs[1].path, "books/x/fig/a.svg");
        assert!(figs.iter().all(|f| !f.present));
        // un SVG con lo stesso nome va al suo posto
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'></svg>";
        let f = add_file(&st, "cinematica-1.svg", svg, "fis").unwrap();
        assert_eq!(f.path, "books/importati/fig/cinematica-1.svg");
        add_figure(&st, "books/x/fig/a.svg", svg).unwrap();
        assert!(add_figure(&st, "books/x/fig/b.svg", b"ciao").is_err());
        assert!(chapter_figures(&st, &a.path).iter().all(|f| f.present));
        let l = list(&st);
        let fig = l.iter().find(|e| e.path == "books/importati/fig/cinematica-1.svg").unwrap();
        assert_eq!(fig.info, "figura di «2 Cinematica»");
        assert_eq!(fig.name, "Figura 2.1: grafico s-t");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn figures_of_questions_go_to_their_path() {
        let (st, dir) = store("figure-quiz");
        assert!(crate::pack::in_pack("content/figure/piano.svg"));
        assert!(!crate::pack::in_pack("content/figure/piano.png"));
        assert!(!crate::pack::in_pack("content/figure/../../x.svg"));
        let q = r#"{"schema":1,"questions":[{"id":"fq1","topic":"sci-u1-t1","type":"fill","text":"Quanto vale l'angolo?","answers":["30"],"explanation":"e","figure":"content/figure/piano.svg"}]}"#;
        add_file(&st, "figure-quiz.json", q.as_bytes(), "sci").unwrap();
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><path d='M0 0L10 10'/></svg>";
        let f = add_file(&st, "piano.svg", svg, "sci").unwrap();
        assert_eq!(f.path, "content/figure/piano.svg");
        let l = list(&st);
        let e = l.iter().find(|e| e.path == "content/figure/piano.svg").unwrap();
        assert_eq!(e.info, "figura di una domanda o flashcard");
        // nel pacchetto esportato c'è anche la figura
        let files = files_of(&st);
        assert!(files.iter().any(|(p, _)| p == "content/figure/piano.svg"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn safe_svg_rejects_external_image_hrefs_and_allows_inline() {
        assert!(safe_svg(b"<svg xmlns='http://www.w3.org/2000/svg'><circle r='5'/></svg>"));
        assert!(safe_svg(b"<svg xmlns='http://www.w3.org/2000/svg'><image href='data:image/png;base64,AA=='/></svg>"));
        assert!(!safe_svg(b"<svg xmlns='http://www.w3.org/2000/svg'><image href='/dev/zero'/></svg>"));
        assert!(!safe_svg(
            b"<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'><image xlink:href='/etc/passwd'/></svg>"
        ));
        assert!(!safe_svg(b"<svg xmlns='http://www.w3.org/2000/svg'><feImage href='file:///etc/hostname'/></svg>"));
    }

    #[test]
    fn add_file_rejects_unsafe_or_non_svg() {
        let dir = std::env::temp_dir().join(format!("tp-svg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir).unwrap();
        assert!(add_file(&store, "bad.svg", b"not an svg", "").is_err());
        assert!(add_file(
            &store,
            "evil.svg",
            b"<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'><image xlink:href='/etc/passwd'/></svg>",
            "",
        )
        .is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
