//! Strumento da riga di comando per lavorare sul repository (usato da Claude in chat).
//!
//!   cargo run -p prep-core --bin prep -- validate          controlla i contenuti
//!   cargo run -p prep-core --bin prep -- stats             copertura domande/flashcard per argomento
//!   cargo run -p prep-core --bin prep -- report            report progressi (markdown)
//!   cargo run -p prep-core --bin prep -- report --json     stesso report in JSON
//!   cargo run -p prep-core --bin prep -- feedback          feedback senza risposta (--all per tutti)
//!   cargo run -p prep-core --bin prep -- pack --out=F.json.gz [--label=L]
//!   cargo run -p prep-core --bin prep -- text FILE        testo di PDF/Word/PowerPoint/… in Markdown
//!                                                         pacchetto contenuti (quiz, flashcard, libri)

use prep_core::content::Content;
use prep_core::model::QKind;
use prep_core::progress::{build_history, compute, exam_pace, Assessment};
use prep_core::session::{Session, SessionKind};
use std::fs;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            out.push(p);
        }
    }
}

fn load_content(root: &Path) -> Content {
    let mut files = Vec::new();
    walk(&root.join("content"), &mut files);
    let texts: Vec<(String, String)> = files
        .iter()
        .map(|p| {
            (
                p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"),
                fs::read_to_string(p).unwrap_or_default(),
            )
        })
        .collect();
    Content::from_files(texts.iter().map(|(a, b)| (a.as_str(), b.as_str())))
}

/// Sessioni salvate, con i completamenti contestati (e non respinti) contati giusti.
fn load_sessions(root: &Path, content: &Content) -> Vec<Session> {
    let mut files = Vec::new();
    walk(&root.join("progress/sessions"), &mut files);
    let mut v = Vec::new();
    for p in files {
        match fs::read_to_string(&p).map(|t| serde_json::from_str::<Session>(&t)) {
            Ok(Ok(s)) => v.push(s),
            _ => eprintln!("sessione non leggibile: {}", p.display()),
        }
    }
    v.sort_by_key(|s| s.ended_at);
    let (fb, status) = load_feedback(root);
    prep_core::contest::Accepted::from_feedback(&fb, &status).apply_to_sessions(
        &mut v,
        content,
        &content.syllabus().exam,
    );
    v
}

fn load_feedback(root: &Path) -> (Vec<prep_core::feedback::Feedback>, prep_core::feedback::FeedbackStatus) {
    let status: prep_core::feedback::FeedbackStatus = fs::read_to_string(root.join("progress/feedback_status.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut files = Vec::new();
    walk(&root.join("progress/feedback"), &mut files);
    let mut list: Vec<prep_core::feedback::Feedback> =
        files.iter().filter_map(|p| fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok())).collect();
    list.sort_by_key(|f| f.created_at);
    (list, status)
}

fn mmss(s: f64) -> String {
    if s <= 0.0 {
        "-".into()
    } else {
        format!("{}:{:02}", (s as u32) / 60, (s as u32) % 60)
    }
}

fn hm(s: u64) -> String {
    if s == 0 {
        "-".into()
    } else if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", (s + 30) / 60)
    } else {
        format!("{} h {:02} min", s / 3600, (s % 3600) / 60)
    }
}

fn pct(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("report");
    let json = args.iter().any(|a| a == "--json");
    let root =
        args.iter().skip(1).find(|a| !a.starts_with("--")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    // testo di un documento (PDF, Word, PowerPoint, OpenDocument, EPUB, HTML) in Markdown
    if cmd == "text" {
        let bytes = fs::read(&root).unwrap_or_else(|e| {
            eprintln!("ERRORE: {}: {e}", root.display());
            std::process::exit(1)
        });
        let r = if bytes.starts_with(b"%PDF") {
            prep_core::pdf::to_markdown(&bytes, &[], 0).map(|(md, _)| md)
        } else {
            prep_core::docs::to_markdown(&bytes, &[]).map(|d| d.md)
        };
        match r {
            Ok(md) => print!("{md}"),
            Err(e) => {
                eprintln!("ERRORE: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let opt = |k: &str| args.iter().find_map(|a| a.strip_prefix(&format!("--{k}=")).map(|s| s.to_string()));
    if cmd == "keygen-release" {
        let (sk, pk) = prep_core::github::keygen_release();
        println!("UPDATE_SIGNING_KEY={sk}");
        println!("TP_UPDATE_PUBKEY={pk}");
        return;
    }
    if cmd == "sign-release" {
        let version = opt("version").unwrap_or_default();
        let channel = opt("channel").unwrap_or_default();
        let sums_path = opt("sums").unwrap_or_else(|| "SHA256SUMS".into());
        let out_path = opt("out").unwrap_or_else(|| "UPDATE_MANIFEST.json".into());
        let sig_path = opt("sig").unwrap_or_else(|| "UPDATE_MANIFEST.sig".into());
        let sk = std::env::var("UPDATE_SIGNING_KEY").unwrap_or_default();
        if version.trim().is_empty() || (channel != "stable" && channel != "beta") || sk.trim().is_empty() {
            eprintln!("ERRORE: servono --version=V --channel=stable|beta e la variabile d'ambiente UPDATE_SIGNING_KEY");
            std::process::exit(1);
        }
        let sums = fs::read_to_string(&sums_path).unwrap_or_else(|e| {
            eprintln!("ERRORE lettura {sums_path}: {e}");
            std::process::exit(1);
        });
        let mut assets = std::collections::BTreeMap::new();
        for line in sums.lines() {
            let mut parts = line.split_whitespace();
            let (Some(sum), Some(file)) = (parts.next(), parts.next()) else { continue };
            let file = file.trim_start_matches('*');
            if sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()) && !file.is_empty() {
                assets.insert(file.to_string(), sum.to_ascii_lowercase());
            }
        }
        if assets.is_empty() {
            eprintln!("ERRORE: nessun asset valido trovato in {sums_path}");
            std::process::exit(1);
        }
        let manifest = prep_core::github::ReleaseManifest { version, channel, assets };
        let bytes = serde_json::to_vec_pretty(&manifest).expect("serializzazione manifest");
        let sig = prep_core::github::sign_release_manifest(&bytes, &sk).unwrap_or_else(|| {
            eprintln!("ERRORE: chiave UPDATE_SIGNING_KEY non valida (attesi 64 caratteri hex)");
            std::process::exit(1);
        });
        fs::write(&out_path, &bytes).expect("scrittura UPDATE_MANIFEST.json");
        fs::write(&sig_path, format!("{sig}\n")).expect("scrittura UPDATE_MANIFEST.sig");
        println!("firmato {out_path} ({} asset) -> {sig_path}", manifest.assets.len());
        return;
    }
    let content = load_content(&root);
    match cmd {
        "pack" => {
            let out = opt("out").unwrap_or_else(|| prep_core::pack::FILE_NAME.to_string());
            let label = opt("label").unwrap_or_default();
            match prep_core::pack::build(&root, &label) {
                Ok((bytes, info)) => {
                    fs::write(&out, &bytes).expect("scrittura del pacchetto");
                    println!(
                        "{out}: {} file, {} domande, {} flashcard, {:.1} MB",
                        info.files,
                        info.questions,
                        info.flashcards,
                        bytes.len() as f64 / 1e6
                    );
                }
                Err(e) => {
                    eprintln!("ERRORE: {e}");
                    std::process::exit(1);
                }
            }
        }
        "check" => {
            let r = prep_core::quality::check(&content, &|p| {
                if !prep_core::pack::in_pack(p) {
                    return None;
                }
                let full = root.join(p);
                if fs::symlink_metadata(&full).is_ok_and(|m| m.file_type().is_symlink()) {
                    return None;
                }
                fs::read_to_string(full).ok()
            });
            for (title, list) in [("ERRORI", &r.errors), ("AVVISI", &r.warnings), ("CONSIGLI", &r.tips)] {
                if !list.is_empty() {
                    println!("{title} ({})", list.len());
                    for x in list.iter() {
                        println!("  - {x}");
                    }
                }
            }
            println!("{}", r.summary());
            if !r.errors.is_empty() {
                std::process::exit(2);
            }
        }
        "validate" => {
            if content.syllabus.is_none() {
                eprintln!("ERRORE: content/syllabus.json mancante o non valido");
                std::process::exit(1);
            }
            let mut warnings = content.warnings.clone();
            let read_book_checked = |rel: &str| -> Option<String> {
                if !prep_core::pack::in_pack(rel) {
                    return None;
                }
                let mut cur = root.to_path_buf();
                for seg in rel.split('/') {
                    cur.push(seg);
                    if fs::symlink_metadata(&cur).is_ok_and(|m| m.file_type().is_symlink()) {
                        return None;
                    }
                }
                fs::read_to_string(cur).ok()
            };
            // rimandi ai libri: file esistente e sezione/pagina trovata
            for b in &content.books {
                for ch in &b.chapters {
                    let Some(md) = read_book_checked(&ch.file) else {
                        warnings.push(format!("libro {}: file mancante o percorso non ammesso {}", b.id, ch.file));
                        continue;
                    };
                    let secs = prep_core::markdown::sections(&prep_core::markdown::parse(&md));
                    for st in &ch.sections {
                        if prep_core::markdown::find_section(&secs, &st.section, None).is_none() {
                            warnings
                                .push(format!("libro {}: sezione '{}' non trovata in {}", b.id, st.section, ch.file));
                        }
                    }
                }
            }
            // file scritti dall'AI dopo una revisione: l'app scarterebbe in silenzio quelli illeggibili
            if let Ok(txt) = fs::read_to_string(root.join("progress/assessment.json")) {
                warnings.extend(prep_core::progress::check_assessment(&txt, &content, chrono::Utc::now()));
            }
            if let Ok(txt) = fs::read_to_string(root.join("progress/feedback_status.json")) {
                let ids = load_feedback(&root).0.into_iter().map(|f| f.id).collect();
                warnings.extend(prep_core::feedback::check_status(&txt, &ids));
            }
            // piano giorno per giorno (progress/plan/): ogni versione si legge, con argomenti e
            // giorni validi (l'app li scarterebbe in silenzio)
            if let Ok(rd) = fs::read_dir(root.join(prep_core::schedule::PLAN_DIR)) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if !name.ends_with(".json") {
                        continue;
                    }
                    let Ok(txt) = fs::read_to_string(e.path()) else { continue };
                    match serde_json::from_str::<prep_core::schedule::Schedule>(&txt) {
                        Err(err) => warnings.push(format!("piano {name}: formato non valido ({err})")),
                        Ok(p) => {
                            for (day, d) in &p.days {
                                if chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").is_err() {
                                    warnings.push(format!("piano {name}: giorno non valido '{day}'"));
                                }
                                for i in &d.topics {
                                    if content.topic(&i.topic).is_none() {
                                        warnings
                                            .push(format!("piano {name}, {day}: argomento sconosciuto '{}'", i.topic));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // strumenti e scorciatoie delle materie
            for s in &content.syllabus().subjects {
                for t in s.tools.iter().filter(|t| *t != prep_core::model::TOOL_PERIODIC_TABLE) {
                    warnings.push(format!("materia {}: strumento sconosciuto '{t}'", s.id));
                }
                for l in &s.links {
                    if content.book(&l.at.book).is_none() {
                        warnings.push(format!(
                            "materia {}: '{}' rimanda al libro {} che non c'è",
                            s.id, l.label, l.at.book
                        ));
                    }
                }
            }
            let links: Vec<(String, &prep_core::model::BookRef)> = content
                .syllabus()
                .subjects
                .iter()
                .flat_map(|s| s.links.iter().map(move |l| (format!("materia {} › {}", s.id, l.label), &l.at)))
                .collect();
            let refs = content
                .questions
                .iter()
                .map(|q| (q.id.clone(), q.book_ref.as_ref()))
                .chain(content.cards.iter().map(|c| (c.id.clone(), c.book_ref.as_ref())))
                .chain(links.into_iter().map(|(id, r)| (id, Some(r))));
            for (id, r) in refs {
                let Some(r) = r else { continue };
                let Some(r) = content.resolve_ref(Some(r), "") else {
                    continue;
                };
                match read_book_checked(&r.file) {
                    None => warnings.push(format!("{id}: file del libro mancante o percorso non ammesso {}", r.file)),
                    Some(md) => {
                        let secs = prep_core::markdown::sections(&prep_core::markdown::parse(&md));
                        if (!r.section.is_empty() || r.page.is_some())
                            && prep_core::markdown::find_section(&secs, &r.section, r.page).is_none()
                        {
                            warnings.push(format!("{id}: sezione '{}' non trovata in {}", r.section, r.file));
                        }
                    }
                }
            }
            // figure di domande e flashcard
            let figs = content
                .questions
                .iter()
                .filter(|q| !q.figure.is_empty())
                .map(|q| (q.id.clone(), q.figure.clone()))
                .chain(content.cards.iter().flat_map(|k| k.figures().map(|f| (k.id.clone(), f.to_string()))))
                .collect::<Vec<_>>();
            for (id, f) in figs {
                if !prep_core::model::is_figure_path(&f) {
                    warnings.push(format!("{id}: figura non ammessa {f} (serve un .svg in content/figure/ o books/)"));
                } else {
                    match read_book_checked(&f) {
                        None => warnings.push(format!("{id}: figura mancante {f}")),
                        Some(svg) if !prep_core::contents::safe_svg(svg.as_bytes()) => {
                            warnings.push(format!("{id}: figura non valida o con rimandi esterni {f}"))
                        }
                        Some(_) => {}
                    }
                }
            }
            // formulari per unità (content/formulari/<id unità>.md)
            let mut formulari = 0;
            if let Ok(rd) = fs::read_dir(root.join(prep_core::formulario::DIR)) {
                let mut names: Vec<String> =
                    rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
                names.sort();
                for name in names {
                    let rel = format!("{}{name}", prep_core::formulario::DIR);
                    let Some(md) = read_book_checked(&rel) else {
                        warnings.push(format!("{rel}: file non ammesso (serve content/formulari/<id unità>.md)"));
                        continue;
                    };
                    formulari += 1;
                    let unit = prep_core::formulario::unit_of_path(&rel).and_then(|u| content.unit(u));
                    warnings.extend(prep_core::formulario::check(&rel, &md, unit));
                }
            }
            for w in &warnings {
                println!("⚠ {w}");
            }
            println!(
                "{} domande ({} mcq, {} completamento), {} flashcard, {formulari} {}, {} avvisi",
                content.questions.len(),
                content.questions.iter().filter(|q| q.kind == QKind::Mcq).count(),
                content.questions.iter().filter(|q| q.kind == QKind::Fill).count(),
                content.cards.len(),
                if formulari == 1 { "formulario" } else { "formulari" },
                warnings.len()
            );
            if !warnings.is_empty() {
                std::process::exit(2);
            }
        }
        "plan" => {
            // piano in vigore (progress/plan/) e, con --propose, la proposta dell'app in JSON: l'AI
            // parte da qui, conserva le modifiche a mano e scrive una versione nuova
            use prep_core::schedule::{propose, Inputs, Schedule};
            let sessions = load_sessions(&root, &content);
            let assessment: Option<Assessment> = fs::read_to_string(root.join("progress/assessment.json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
            let h = build_history(&sessions);
            let p = compute(&content, &h, assessment.as_ref());
            let now = chrono::Utc::now();
            let today = chrono::Local::now().date_naive();
            let current = Schedule::latest_in(&root.join(prep_core::schedule::PLAN_DIR), &content, now);
            if args.iter().any(|a| a == "--propose") {
                let exams: Vec<(String, chrono::NaiveDate)> = content
                    .syllabus()
                    .exam
                    .dates
                    .iter()
                    .filter_map(|d| {
                        chrono::NaiveDate::parse_from_str(&d.date, "%Y-%m-%d").ok().map(|x| (d.label.clone(), x))
                    })
                    .collect();
                let set = current.as_ref().map(|c| c.week_minutes).unwrap_or([0; 7]);
                let s = propose(&Inputs {
                    content: &content,
                    progress: &p,
                    history: &h,
                    today,
                    exams,
                    minutes: set,
                    sim_days: current.as_ref().map(|c| c.sim_days).unwrap_or(3),
                    variant: 0,
                });
                println!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
                return;
            }
            match current {
                None => println!(
                    "Nessun piano in {} (prep -- plan --propose per la proposta dell'app).",
                    prep_core::schedule::PLAN_DIR
                ),
                Some(s) => {
                    println!("Piano di «{}» del {}: {}", s.by, s.updated_at.to_rfc3339(), s.title);
                    if !s.why.is_empty() {
                        println!("{}", s.why);
                    }
                    println!("minuti per giorno (lun..dom, 0 = dallo storico): {:?} · simulazioni: {} giorni · ridistribuzione automatica: {}", s.week_minutes, s.sim_days, if s.auto { "sì" } else { "no" });
                    for (d, day) in s.days.range(prep_core::schedule::day_key(today)..) {
                        let items: Vec<String> = day
                            .topics
                            .iter()
                            .map(|i| {
                                format!(
                                    "{} {} dom.",
                                    content.topic(&i.topic).map(|t| t.name.as_str()).unwrap_or(&i.topic),
                                    i.questions
                                )
                            })
                            .collect();
                        let tag = if day.sim {
                            " [simulazione]"
                        } else if day.rest {
                            " [riposo]"
                        } else {
                            ""
                        };
                        println!(
                            "{d}{tag}: {}{}",
                            items.join(" · "),
                            if day.review > 0 { format!(" · ripasso {}", day.review) } else { String::new() }
                        );
                    }
                    for m in &s.milestones {
                        println!("traguardo: {} (entro {})", m.text, m.by);
                    }
                }
            }
        }
        "feedback" => {
            // feedback ancora senza risposta (o tutti con --all)
            let all = args.iter().any(|a| a == "--all");
            let (list, status) = load_feedback(&root);
            let mut n = 0;
            for f in list {
                let st = status.items.get(&f.id);
                if !all && st.is_some() {
                    continue;
                }
                n += 1;
                println!(
                    "## {} · {} {}{}",
                    f.id,
                    f.kind,
                    f.category,
                    f.rating.map(|r| format!(" · voto {r}/5")).unwrap_or_default()
                );
                if !f.context.is_empty() {
                    println!("contesto: {}", f.context);
                }
                if let Some(s) = &f.session {
                    println!("sessione: {s}");
                }
                if let Some(i) = &f.item {
                    match content.question(i) {
                        Some(q) => println!("domanda {i}: {}", q.text),
                        None => println!("elemento: {i}"),
                    }
                }
                if f.kind == prep_core::contest::KIND {
                    let answers = f.item.as_deref().and_then(|i| content.question(i)).map(|q| q.answers.join(" | "));
                    println!(
                        "CONTESTATA: l'utente chiede di accettare «{}» (risposte nel pacchetto: {}).\n\
                         Se è giusta aggiungila ad `answers` e rispondi «integrato»; se no «non applicabile» \
                         con il motivo (la risposta torna sbagliata nei progressi).",
                        f.given.as_deref().unwrap_or(""),
                        answers.unwrap_or_else(|| "domanda non trovata".into())
                    );
                }
                println!("\n{}\n", if f.text.is_empty() { "(nessun testo)" } else { &f.text });
                if let Some(st) = st {
                    println!("→ {}: {}\n", st.status, st.reply);
                }
            }
            if n == 0 {
                println!("Nessun feedback da leggere.");
            }
        }
        "stats" => {
            for s in &content.syllabus().subjects {
                println!("## {}", s.name);
                for u in &s.units {
                    let mcq = content.questions_in_unit(u).filter(|q| q.kind == QKind::Mcq).count();
                    let fill = content.questions_in_unit(u).filter(|q| q.kind == QKind::Fill).count();
                    let cards = content.cards_in_unit(u).count();
                    println!("- U{} {} (CFU {}): {mcq} mcq, {fill} fill, {cards} flashcard", u.n, u.name, u.cfu);
                    for t in &u.topics {
                        let q = content.questions.iter().filter(|q| q.topic == t.id).count();
                        let c = content.cards.iter().filter(|c| c.topic == t.id).count();
                        let mark = if q == 0 { " ← SCOPERTO" } else { "" };
                        println!("    - {} {}: {q} domande, {c} flashcard{mark}", t.id, t.name);
                    }
                }
            }
        }
        _ => {
            let sessions = load_sessions(&root, &content);
            let assessment: Option<Assessment> = fs::read_to_string(root.join("progress/assessment.json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
            let h = build_history(&sessions);
            let p = compute(&content, &h, assessment.as_ref());
            if json {
                let flagged: Vec<_> = h.flagged.iter().collect();
                let (dontknow, wrong): (Vec<&String>, Vec<&String>) =
                    h.last_wrong.iter().partition(|id| prep_core::progress::last_dont_know(&content, &h, id));
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "progress": p, "flagged": flagged, "last_wrong": wrong, "last_dontknow": dontknow,
                        "sessions": sessions.len()
                    }))
                    .unwrap()
                );
                return;
            }
            println!("# Report progressi\n");
            println!(
                "Sessioni: {} · ultima attività: {} · revisione AI: {}\n",
                sessions.len(),
                h.last_activity.map(|t| t.to_rfc3339()).unwrap_or("-".into()),
                assessment.as_ref().map(|a| a.generated_at.to_rfc3339()).unwrap_or("nessuna".into())
            );
            println!("**Totale: {}**\n", pct(p.overall));
            for s in &p.subjects {
                println!(
                    "## {} — {} · punteggio atteso {:.1}/{:.1} · {} insicure\n",
                    s.name,
                    pct(s.mastery),
                    s.predicted,
                    content.syllabus().exam.questions as f64 * content.syllabus().exam.correct,
                    s.flagged
                );
                println!("| Unità/argomento | mostrato | auto | AI | acc | cop | viste q/c | prove | insic. | err. | non s. | t medio | t totale |");
                println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
                for u in &s.units {
                    println!(
                        "| **U{} {}** (CFU {}) | **{}** | | | | | | | {} | | | {} | {} |",
                        u.n,
                        u.name,
                        u.cfu,
                        pct(u.mastery),
                        u.flagged,
                        mmss(u.avg_secs),
                        hm(u.total_secs)
                    );
                    for t in &u.topics {
                        println!(
                            "| {} {} | {} | {} | {} | {} | {} | {}/{} · {}/{} | {} | {} | {} | {} | {} | {} |",
                            t.id,
                            t.name,
                            pct(t.mastery),
                            pct(t.auto),
                            t.ai.map(pct).unwrap_or("-".into()),
                            pct(t.accuracy),
                            pct(t.coverage),
                            t.seen_questions,
                            t.questions,
                            t.seen_cards,
                            t.cards,
                            t.attempts,
                            t.flagged,
                            t.wrong,
                            t.dontknow,
                            mmss(t.avg_secs),
                            hm(t.total_secs)
                        );
                    }
                }
                println!();
            }
            let pace = exam_pace(content.syllabus().exam.minutes, content.syllabus().exam.questions);
            println!("## Tempi (ritmo d'esame: {} per domanda)\n", mmss(pace));
            let mut slow: Vec<_> = p
                .subjects
                .iter()
                .flat_map(|s| s.units.iter().flat_map(|u| u.topics.iter()))
                .filter(|t| t.timed >= 2)
                .collect();
            slow.sort_by(|a, b| b.avg_secs.partial_cmp(&a.avg_secs).unwrap());
            println!("- **Totale**: {} di studio cronometrato, media {} a domanda", hm(p.total_secs), mmss(p.avg_secs));
            for s in &p.subjects {
                println!(
                    "- {}: {} in totale, media {} a domanda su {} risposte",
                    s.name,
                    hm(s.total_secs),
                    mmss(s.avg_secs),
                    s.timed
                );
                for u in &s.units {
                    if u.total_secs > 0 {
                        println!("  - U{} {}: {} · media {}", u.n, u.name, hm(u.total_secs), mmss(u.avg_secs));
                    }
                }
            }
            println!("\nArgomenti più lenti:");
            for t in slow.iter().take(10) {
                let flag = if t.avg_secs > pace { " ⚠ oltre il ritmo d'esame" } else { "" };
                println!(
                    "- {} {}: {} ({} risposte, acc {}){flag}",
                    t.id,
                    t.name,
                    mmss(t.avg_secs),
                    t.timed,
                    pct(t.accuracy)
                );
            }
            println!();
            println!("## Domande segnalate come insicure\n");
            let mut fl: Vec<&String> = h.flagged.iter().collect();
            fl.sort();
            for id in fl {
                if let Some(q) = content.question(id) {
                    println!("- `{id}` ({}) {}", q.topic, q.text.replace('\n', " "));
                } else if let Some(c) = content.card(id) {
                    println!("- `{id}` (flashcard, {}) {}", c.topic, c.front.replace('\n', " "));
                } else {
                    println!("- `{id}` (non più nei contenuti)");
                }
            }
            // «non sapute» (lacune) a parte dalle sbagliate (errori veri o distrazioni)
            let (mut dk, mut wr): (Vec<&String>, Vec<&String>) =
                h.last_wrong.iter().partition(|id| prep_core::progress::last_dont_know(&content, &h, id));
            for (title, list) in [
                ("Ultima risposta sbagliata/omessa", &mut wr),
                ("Non sapute (ultima risposta «Non lo so»: lacune, non distrazioni)", &mut dk),
            ] {
                println!("\n## {title}\n");
                list.sort();
                for id in list.iter() {
                    if let Some(q) = content.question(id) {
                        println!("- `{id}` ({}) {}", q.topic, q.text.replace('\n', " "));
                    }
                }
            }
            // tipo di errore scelto da chi studia dopo l'errore (campo `why`)
            println!("\n## Tipi di errore\n");
            let why_items: Vec<&prep_core::session::Item> =
                // le ripetizioni no: risposte appena viste (vedi SessionKind::Drill)
                sessions
                    .iter()
                    .filter(|s| !matches!(s.kind, SessionKind::Drill | SessionKind::Terms))
                    .flat_map(|s| s.items.iter())
                    .filter(|i| i.why.is_some())
                    .collect();
            let fmt = |c: [u32; 4]| {
                prep_core::session::WHY
                    .iter()
                    .zip(c)
                    .filter(|(_, n)| *n > 0)
                    .map(|((id, _), n)| format!("{id} {n}"))
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            if why_items.is_empty() {
                println!("Nessun errore con il tipo segnato.");
            } else {
                println!("- Totale: {}", fmt(prep_core::session::why_counts(why_items.iter().copied())));
                let mut by_subject: std::collections::BTreeMap<String, Vec<&prep_core::session::Item>> =
                    Default::default();
                let mut by_topic: std::collections::BTreeMap<String, Vec<&prep_core::session::Item>> =
                    Default::default();
                for it in &why_items {
                    let sub = content.subject_of_topic(&it.topic).map(|x| x.name.clone()).unwrap_or_else(|| "?".into());
                    by_subject.entry(sub).or_default().push(it);
                    by_topic.entry(it.topic.clone()).or_default().push(it);
                }
                println!("\nPer materia:\n");
                for (sub, v) in &by_subject {
                    println!("- {sub}: {}", fmt(prep_core::session::why_counts(v.iter().copied())));
                }
                println!("\nPer argomento (i più frequenti):\n");
                let mut topics: Vec<_> = by_topic.into_iter().collect();
                topics.sort_by_key(|(t, v)| (std::cmp::Reverse(v.len()), t.clone()));
                for (t, v) in topics.into_iter().take(20) {
                    let name = content.topic(&t).map(|x| x.name.clone()).unwrap_or_else(|| t.clone());
                    println!("- {name} (`{t}`): {}", fmt(prep_core::session::why_counts(v.iter().copied())));
                }
            }
            // completamenti riscritti giusti dopo l'avviso di refuso (campo `typo`)
            let mut typos: std::collections::BTreeMap<String, u32> = Default::default();
            for it in sessions
                .iter()
                .filter(|s| !matches!(s.kind, SessionKind::Drill | SessionKind::Terms))
                .flat_map(|s| s.items.iter())
                .filter(|i| i.typo)
            {
                *typos.entry(it.topic.clone()).or_default() += 1;
            }
            if !typos.is_empty() {
                let total: u32 = typos.values().sum();
                let mut v: Vec<_> = typos.into_iter().collect();
                v.sort_by_key(|(t, n)| (std::cmp::Reverse(*n), t.clone()));
                let list = v
                    .iter()
                    .take(10)
                    .map(|(t, n)| format!("{} {n}", content.topic(t).map(|x| x.name.as_str()).unwrap_or(t)))
                    .collect::<Vec<_>>()
                    .join(" · ");
                println!("\nRefusi corretti (giuste solo dopo l'avviso, all'esame sbagliate): {total} — {list}");
            }
            // «Avanti» premuto prima della fine dell'attesa dopo un errore (campo `skip_read`)
            let hurried = sessions.iter().flat_map(|s| s.items.iter()).filter(|i| i.skip_read).count();
            if let Some(l) = prep_core::pace::skipped_line(hurried) {
                println!("\n{l}.");
            }
            println!("\n## Spiegazioni scritte sulle flashcard (ultime 30)\n");
            let mut notes: Vec<(&Session, &prep_core::session::Item)> = sessions
                .iter()
                .flat_map(|s| s.items.iter().filter(|i| i.note.is_some()).map(move |i| (s, i)))
                .collect();
            notes.sort_by_key(|(s, _)| std::cmp::Reverse(s.ended_at));
            for (s, it) in notes.into_iter().take(30) {
                let card = content.card(&it.id);
                println!(
                    "- {} `{}` voto {}{}\n  - carta: {}\n  - risposta: {}\n  - spiegazione: {}",
                    s.ended_at.format("%Y-%m-%d"),
                    it.id,
                    it.grade.unwrap_or(0),
                    if it.unsure { " (insicura)" } else { "" },
                    card.map(|c| c.front.as_str()).unwrap_or("?"),
                    card.map(|c| c.back.as_str()).unwrap_or("?"),
                    it.note.as_deref().unwrap_or("")
                );
            }
            println!("\n## Simulazioni d'esame\n");
            for s in sessions.iter().filter(|s| s.kind == SessionKind::Exam) {
                // più materie: una riga per materia, con la soglia applicata a ciascuna
                let subj = s.by_subject(&content, &content.syllabus().exam);
                if subj.len() > 1 {
                    for x in &subj {
                        let sc = &x.score;
                        println!(
                            "- {} {}: {:.1}/{:.0} punti, {} ({} ok / {} err / {} omesse, {} insicure, {} min)",
                            s.ended_at.format("%Y-%m-%d %H:%M"),
                            x.subject,
                            sc.points,
                            sc.max,
                            if sc.passed == Some(true) { "superata" } else { "non superata" },
                            sc.correct,
                            sc.wrong,
                            sc.omitted,
                            sc.unsure,
                            (x.secs + 30) / 60
                        );
                    }
                    continue;
                }
                if let Some(sc) = &s.score {
                    println!(
                        "- {} {}: {:.1} punti ({} ok / {} err / {} omesse, {} insicure)",
                        s.ended_at.format("%Y-%m-%d %H:%M"),
                        s.subject.clone().unwrap_or_default(),
                        sc.points,
                        sc.correct,
                        sc.wrong,
                        sc.omitted,
                        sc.unsure
                    );
                }
            }
        }
    }
}
