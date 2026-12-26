//! Il foglio dei file: «Esporta il pacchetto» (fonti e parti a scelta, per chi studia lo stesso
//! esame), «Backup» (tutto quello che serve per ripartire, parti a scelta) e «Ripristina dal
//! backup». Lo stesso foglio per i tre: righe con interruttore, un riquadro fisso, il riepilogo
//! con la dimensione (calcolata in background) e l'azione.

use super::*;
use crate::FsRowVM;
use prep_core::backup::{self, Parts};
use prep_core::pack::PackFilter;
use std::path::Path;

const EXPORT_CHIPS: [&str; 2] = ["Tutto", "Solo quiz e flashcard"];

pub(super) enum Sheet {
    Export {
        f: PackFilter,
        consent: bool,
    },
    Backup {
        parts: Parts,
    },
    /// `path`: il file scelto, spostato fuori da import/ finché il foglio è aperto
    Restore {
        path: PathBuf,
        sum: backup::Summary,
        parts: Parts,
    },
}

pub(super) struct FileSheet {
    pub sheet: Sheet,
    /// dimensione stimata del file (byte) per la scelta in vigore, se già calcolata
    size: Option<usize>,
    busy: bool,
}

/// Dove aspetta il backup scelto mentre il foglio di ripristino è aperto.
fn pending_path(base: &Path) -> PathBuf {
    base.join("restore-pending.json.gz")
}

fn size_text(n: usize) -> String {
    if n < 1_000_000 {
        format!("{} kB", n.div_ceil(1000).max(1))
    } else {
        format!("{:.1} MB", n as f64 / 1e6).replace('.', ",")
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", simsrc::it_num(n), if n == 1 { one } else { many })
}

impl Ctrl {
    // ---------- apertura ----------

    /// Gestisci contenuti › «Esporta il pacchetto».
    pub(super) fn export_sheet_open(&mut self) {
        if self.content.questions.is_empty() && self.content.books.is_empty() {
            self.toast("Nessun contenuto da esportare in questo esame");
            return;
        }
        self.fs_show(Sheet::Export { f: PackFilter::default(), consent: false });
    }

    /// Impostazioni › «Crea un backup».
    pub(super) fn backup_sheet_open(&mut self) {
        let parts = Parts { contents: true, progress: true, settings: true, identity: false };
        self.fs_show(Sheet::Backup { parts });
    }

    /// Impostazioni › «Ripristina da un backup»: si sceglie il file come per un pacchetto; quando
    /// arriva (vedi [`Ctrl::import_staged_file`]) si riconosce e si apre il foglio.
    pub(super) fn restore_pick(&mut self) {
        self.pick_pack();
    }

    /// Un backup scelto o ricevuto («Apri con»): lo si legge in background e si apre il foglio,
    /// che è la conferma (niente si applica prima).
    pub(super) fn restore_staged(&mut self, p: PathBuf) {
        let base = self.store.base.clone();
        let dst = pending_path(&base);
        let _ = vfs::remove_file(&dst);
        if vfs::rename(&p, &dst).is_err() {
            let _ = vfs::remove_file(&p);
            self.toast("Backup non leggibile");
            return;
        }
        self.importing = true;
        spawn_background(move || {
            let res = vfs::read(&dst).map_err(|e| e.to_string()).and_then(|b| backup::inspect(&b));
            let _ = slint::invoke_from_event_loop(move || {
                with_ctrl(|c| {
                    c.importing = false;
                    match res {
                        Ok(sum) => {
                            let parts = Parts {
                                contents: sum.contents,
                                progress: sum.progress,
                                settings: sum.settings,
                                identity: false,
                            };
                            c.fs_show(Sheet::Restore { path: dst, sum, parts });
                        }
                        Err(e) => {
                            let _ = vfs::remove_file(&dst);
                            c.toast(format!("Backup non ripristinabile: {e}"));
                        }
                    }
                })
            });
        });
    }

    fn fs_show(&mut self, sheet: Sheet) {
        self.fsheet = Some(FileSheet { sheet, size: None, busy: false });
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_fs_open(true);
        st.set_sheet_open(true);
        self.fs_changed();
    }

    pub(super) fn fs_close(&mut self, go: bool) {
        if go {
            self.fs_go();
            return;
        }
        if self.fsheet.as_ref().is_some_and(|f| f.busy) {
            return;
        }
        if let Some(FileSheet { sheet: Sheet::Restore { path, .. }, .. }) = &self.fsheet {
            let _ = vfs::remove_file(path);
        }
        self.fsheet = None;
        self.export_ask.clear();
        self.fs_gen += 1;
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_fs_open(false);
        st.set_sheet_open(false);
    }

    // ---------- scelte ----------

    pub(super) fn fs_toggle(&mut self, id: &str) {
        let Some(fs) = self.fsheet.as_mut().filter(|f| !f.busy) else { return };
        match &mut fs.sheet {
            Sheet::Export { f, .. } => match id {
                "books" => f.books = !f.books,
                "cards" => f.cards = !f.cards,
                "tools" => f.tools = !f.tools,
                g => {
                    let g = g.strip_prefix("src:").unwrap_or(g).to_string();
                    match f.off_sources.iter().position(|x| *x == g) {
                        Some(i) => {
                            f.off_sources.remove(i);
                        }
                        None => f.off_sources.push(g),
                    }
                }
            },
            Sheet::Backup { parts } | Sheet::Restore { parts, .. } => match id {
                "contents" => parts.contents = !parts.contents,
                "progress" => parts.progress = !parts.progress,
                "settings" => parts.settings = !parts.settings,
                "identity" => parts.identity = !parts.identity,
                _ => {}
            },
        }
        self.fs_changed();
    }

    pub(super) fn fs_chip(&mut self, i: i32) {
        if let Some(FileSheet { sheet: Sheet::Export { f, .. }, busy: false, .. }) = self.fsheet.as_mut() {
            *f = PackFilter { off_sources: Vec::new(), books: i == 0, cards: true, tools: i == 0 };
        }
        self.fs_changed();
    }

    pub(super) fn fs_consent(&mut self, v: bool) {
        if let Some(FileSheet { sheet: Sheet::Export { consent, .. }, .. }) = self.fsheet.as_mut() {
            *consent = v;
        }
        self.fs_refresh();
    }

    /// Scelta cambiata: la dimensione si ricalcola in background.
    fn fs_changed(&mut self) {
        self.fs_gen += 1;
        let gen = self.fs_gen;
        let Some(fs) = self.fsheet.as_mut() else { return };
        fs.size = None;
        let base = self.store.base.clone();
        let mirror = self.store.root.join("mirror");
        let job: Option<Box<dyn FnOnce() -> Option<usize> + Send>> = match &fs.sheet {
            Sheet::Export { f, .. } => {
                let f = f.clone();
                Some(Box::new(move || prep_core::pack::build_filtered(&mirror, "", &f, 1).ok().map(|(b, _)| b.len())))
            }
            Sheet::Backup { parts } => {
                let parts = *parts;
                (parts.contents || parts.progress || parts.settings || parts.identity).then(
                    || -> Box<dyn FnOnce() -> Option<usize> + Send> {
                        Box::new(move || backup::create(&base, parts, "").ok().map(|b| b.len()))
                    },
                )
            }
            Sheet::Restore { .. } => None,
        };
        if let Some(job) = job {
            spawn_background(move || {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    std::thread::sleep(Duration::from_millis(300));
                    let still_current = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                    let flag = still_current.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    let _ = slint::invoke_from_event_loop(move || {
                        with_ctrl(|c| flag.store(c.fs_gen == gen, std::sync::atomic::Ordering::Relaxed));
                        let _ = tx.send(());
                    });
                    if rx.recv_timeout(Duration::from_secs(2)).is_err()
                        || !still_current.load(std::sync::atomic::Ordering::Relaxed)
                    {
                        return;
                    }
                }
                let n = job();
                let _ = slint::invoke_from_event_loop(move || {
                    with_ctrl(|c| {
                        if c.fs_gen == gen {
                            if let Some(fs) = c.fsheet.as_mut() {
                                fs.size = n;
                            }
                            c.fs_refresh();
                        }
                    })
                });
            });
        }
        self.fs_refresh();
    }

    // ---------- vista ----------

    pub(super) fn fs_refresh(&mut self) {
        let Some(fs) = self.fsheet.as_ref() else { return };
        let row = |id: &str, head: &str, name: &str, sub: String, badge: &str, on: bool| FsRowVM {
            id: ss(id),
            head: ss(head),
            name: ss(name),
            sub: ss(sub),
            badge: ss(badge),
            on,
            first: false,
            last: false,
        };
        let mut rows: Vec<FsRowVM> = Vec::new();
        let exam = self.exams.get(&self.exams.active).map(|e| e.name.clone()).unwrap_or_default();
        let (title, sub, chip, note_title, note, warn, consent, consent_on, ok, action, can);
        let size = fs.size.map(size_text);
        match &fs.sheet {
            Sheet::Export { f, consent: c } => {
                // fonti di domande, dalla più grande
                let mut groups: BTreeMap<String, (usize, usize, bool, bool, BTreeSet<String>)> = BTreeMap::new();
                for q in &self.content.questions {
                    let e = groups.entry(q.source_group()).or_default();
                    match q.kind {
                        QKind::Mcq => e.0 += 1,
                        QKind::Fill => e.1 += 1,
                    }
                    e.2 |= prep_core::model::source_group(&q.source) == "Prove d'esame";
                    e.4.insert(q.source.clone());
                }
                let mut gv: Vec<_> = groups.into_iter().collect();
                gv.sort_by(|a, b| (b.1 .0 + b.1 .1).cmp(&(a.1 .0 + a.1 .1)).then(a.0.cmp(&b.0)));
                let mut n_q = 0;
                for (g, (m, fl, official, _, sources)) in &gv {
                    let low = g.to_lowercase();
                    let ai = low.starts_with("claude") || low.contains(" ai");
                    let on = !f.off_sources.contains(g);
                    if on {
                        n_q += m + fl;
                    }
                    let sub = if *official {
                        if sources.len() > 1 {
                            format!(
                                "{} · {}",
                                plural(sources.len(), "appello", "appelli"),
                                plural(m + fl, "domanda", "domande")
                            )
                        } else {
                            format!("{} · prova d'esame", plural(m + fl, "domanda", "domande"))
                        }
                    } else {
                        let mut s = format!(
                            "{} a risposta multipla · {} completamenti",
                            simsrc::it_num(*m),
                            simsrc::it_num(*fl)
                        );
                        if ai {
                            s.push_str(" · scritte dall'AI");
                        }
                        s
                    };
                    rows.push(row(
                        &format!("src:{g}"),
                        "DOMANDE",
                        g,
                        sub,
                        if *official { "PUBBLICHE" } else { "" },
                        on,
                    ));
                }
                let chapters: usize = self.content.books.iter().map(|b| b.chapters.len()).sum();
                if !self.content.books.is_empty() {
                    let sub = format!(
                        "{} · {} · figure comprese",
                        plural(self.content.books.len(), "libro", "libri"),
                        plural(chapters, "capitolo", "capitoli")
                    );
                    rows.push(row("books", "ANCHE", "Libri", sub, "", f.books));
                }
                if !self.content.cards.is_empty() {
                    rows.push(row(
                        "cards",
                        "ANCHE",
                        "Flashcard",
                        plural(self.content.cards.len(), "carta", "carte"),
                        "",
                        f.cards,
                    ));
                }
                if !self.content.tools.is_empty() {
                    let names: Vec<&str> = self.content.tools.iter().map(|t| t.title.as_str()).collect();
                    let sub = match names.len() {
                        1 => names[0].to_string(),
                        2 => format!("{} e {}", names[0], names[1]),
                        n => format!("{}, {} e altri {}", names[0], names[1], n - 2),
                    };
                    rows.push(row("tools", "ANCHE", "Strumenti", sub, "", f.tools));
                }
                title = "Esporta il pacchetto".to_string();
                sub = format!("{exam} in un file.");
                chip = if f.off_sources.is_empty() && f.cards && f.books == f.tools {
                    if f.books {
                        0
                    } else {
                        1
                    }
                } else {
                    -1
                };
                note_title = "I tuoi dati restano qui";
                note = "Progressi, obiettivi e piano, revisione AI, feedback e contestazioni non entrano mai nel file.";
                warn = if n_q == 0 { "Accendi almeno una fonte di domande.".to_string() } else { String::new() };
                consent = "Ho il diritto di condividere questo materiale con chi lo riceve";
                consent_on = *c;
                ok = if n_q == 0 {
                    String::new()
                } else {
                    let mut p = vec![plural(n_q, "domanda", "domande")];
                    if f.cards && !self.content.cards.is_empty() {
                        p.push(plural(self.content.cards.len(), "flashcard", "flashcard"));
                    }
                    if !self.content.books.is_empty() {
                        p.push(if f.books { plural(chapters, "capitolo", "capitoli") } else { "senza libri".into() });
                    }
                    p.push(size.as_ref().map(|s| format!("circa {s}")).unwrap_or_else(|| "calcolo…".into()));
                    p.join(" · ")
                };
                action = "Esporta";
                can = n_q > 0 && *c && !fs.busy;
            }
            Sheet::Backup { parts } => {
                let n_exams = self.exams.exams.len();
                let names: Vec<&str> = self.exams.exams.iter().map(|e| e.name.as_str()).collect();
                rows.push(row(
                    "contents",
                    "COSA SALVARE",
                    "Contenuti degli esami",
                    if n_exams == 1 {
                        format!("{} · domande, flashcard, libri e strumenti", names[0])
                    } else {
                        format!("{} · domande, flashcard, libri e strumenti", plural(n_exams, "esame", "esami"))
                    },
                    "",
                    parts.contents,
                ));
                rows.push(row(
                    "progress",
                    "COSA SALVARE",
                    "Progressi",
                    format!(
                        "{} · obiettivi e piano, revisione AI, feedback e contestazioni",
                        plural(self.sessions.len(), "sessione", "sessioni")
                    ),
                    "",
                    parts.progress,
                ));
                rows.push(row(
                    "settings",
                    "COSA SALVARE",
                    "Preferenze",
                    "nome, foto, tema e colori, promemoria, concentrazione, fonti delle simulazioni".into(),
                    "",
                    parts.settings,
                ));
                rows.push(row(
                    "identity",
                    "COSA SALVARE",
                    "Profilo, gruppi e storico",
                    format!(
                        "il tuo id nei gruppi, {}, la stanza dei tuoi dispositivi, il tempo di studio",
                        plural(self.groups.groups.len(), "gruppo", "gruppi")
                    ),
                    "CHIAVI",
                    parts.identity,
                ));
                title = "Crea un backup".to_string();
                sub = "Per ripartire dopo una disinstallazione o su un altro dispositivo.".to_string();
                chip = -1;
                note_title = "Mai nel file";
                note = "Il token di GitHub e l'identità di questo dispositivo.";
                warn = if parts.identity {
                    "«Profilo, gruppi e storico» contiene le chiavi dei tuoi gruppi e dispositivi: chi ha il file può presentarsi come te. Tienilo per te.".to_string()
                } else {
                    String::new()
                };
                consent = "";
                consent_on = false;
                let any = parts.contents || parts.progress || parts.settings || parts.identity;
                ok = if !any {
                    String::new()
                } else {
                    size.as_ref().map(|s| format!("circa {s}")).unwrap_or_else(|| "calcolo…".into())
                };
                action = "Salva il backup";
                can = any && !fs.busy;
            }
            Sheet::Restore { sum, parts, .. } => {
                if sum.contents {
                    let ex: Vec<String> = sum
                        .exams
                        .iter()
                        .filter(|e| e.2 > 0)
                        .map(|e| {
                            if self.exams.get(&e.0).is_some() {
                                format!("{}: sostituisce quelli di qui", e.1)
                            } else {
                                format!("{}: nuovo qui", e.1)
                            }
                        })
                        .collect();
                    rows.push(row(
                        "contents",
                        "COSA RIPRISTINARE",
                        "Contenuti degli esami",
                        ex.join(" · "),
                        "",
                        parts.contents,
                    ));
                }
                if sum.progress {
                    let ses: usize = sum.exams.iter().map(|e| e.4).sum();
                    let files: usize = sum.exams.iter().map(|e| e.3).sum();
                    rows.push(row(
                        "progress",
                        "COSA RIPRISTINARE",
                        "Progressi",
                        format!(
                            "{}, {} in tutto · si aggiungono solo quelli che mancano",
                            plural(ses, "sessione", "sessioni"),
                            plural(files, "file", "file")
                        ),
                        "",
                        parts.progress,
                    ));
                }
                if sum.settings {
                    rows.push(row(
                        "settings",
                        "COSA RIPRISTINARE",
                        "Preferenze",
                        "nome, foto, tema e colori, promemoria, concentrazione".into(),
                        "",
                        parts.settings,
                    ));
                }
                if sum.identity {
                    rows.push(row(
                        "identity",
                        "COSA RIPRISTINARE",
                        "Profilo, gruppi e storico",
                        format!(
                            "il tuo id, {}, la stanza dei tuoi dispositivi, il tempo di studio · solo se il file è tuo",
                            plural(sum.groups, "gruppo", "gruppi")
                        ),
                        "CHIAVI",
                        parts.identity,
                    ));
                }
                title = "Ripristina dal backup".to_string();
                sub = format!("Backup del {}.", short_date(&sum.created));
                chip = -1;
                note_title = "Niente va perso";
                note = "I progressi presenti restano. Restano di questo dispositivo anche il token di GitHub e l'identità.";
                warn = if parts.contents && sum.exams.iter().any(|e| e.2 > 0 && self.exams.get(&e.0).is_some()) {
                    "I contenuti degli esami già installati vengono sostituiti da quelli del backup (i progressi restano).".to_string()
                } else {
                    String::new()
                };
                consent = "";
                consent_on = false;
                ok = String::new();
                action = "Ripristina";
                can = !fs.busy
                    && ((parts.contents && sum.contents)
                        || (parts.progress && sum.progress)
                        || (parts.settings && sum.settings)
                        || (parts.identity && sum.identity));
            }
        }
        // primo e ultimo di ogni sezione; il titolo resta solo sul primo
        let heads: Vec<SharedString> = rows.iter().map(|r| r.head.clone()).collect();
        let n = rows.len();
        for (i, r) in rows.iter_mut().enumerate() {
            r.first = i == 0 || heads[i - 1] != heads[i];
            r.last = i + 1 == n || heads[i + 1] != heads[i];
            if !r.first {
                r.head = SharedString::default();
            }
        }
        let busy = fs.busy;
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_fs_kind(match fs.sheet {
            Sheet::Export { .. } => 0,
            Sheet::Backup { .. } => 1,
            Sheet::Restore { .. } => 2,
        });
        st.set_fs_ask(ss(if matches!(fs.sheet, Sheet::Export { .. }) { self.export_ask.as_str() } else { "" }));
        st.set_fs_title(ss(title));
        st.set_fs_sub(ss(sub));
        st.set_fs_chips(model(if matches!(fs.sheet, Sheet::Export { .. }) {
            EXPORT_CHIPS.iter().map(ss).collect()
        } else {
            Vec::new()
        }));
        st.set_fs_chip(chip);
        st.set_fs_rows(model(rows));
        st.set_fs_note_title(ss(note_title));
        st.set_fs_note(ss(note));
        st.set_fs_warn(ss(warn));
        st.set_fs_consent(ss(consent));
        st.set_fs_consent_on(consent_on);
        st.set_fs_ok(ss(ok));
        st.set_fs_action(ss(if busy { "Un momento…" } else { action }));
        st.set_fs_can(can);
    }

    // ---------- azione ----------

    fn fs_go(&mut self) {
        let Some(fs) = self.fsheet.as_mut().filter(|f| !f.busy) else { return };
        fs.busy = true;
        let base = self.store.base.clone();
        let mirror = self.store.root.join("mirror");
        match &fs.sheet {
            Sheet::Export { f, .. } => {
                let f = f.clone();
                let label = format!("esportato il {}", chrono::Local::now().format("%d/%m/%Y"));
                let name = format!("{}.json.gz", prep_core::exams::slug(&self.exams.active));
                spawn_background(move || {
                    let res = prep_core::pack::build_filtered(&mirror, &label, &f, 9).map(|(b, _)| b);
                    let _ = slint::invoke_from_event_loop(move || with_ctrl(|c| c.fs_deliver(&name, res)));
                });
            }
            Sheet::Backup { parts } => {
                let parts = *parts;
                let name = format!("tremendous-preparator-backup-{}.json.gz", chrono::Local::now().format("%Y%m%d"));
                spawn_background(move || {
                    let res = backup::create(&base, parts, env!("CARGO_PKG_VERSION"));
                    let _ = slint::invoke_from_event_loop(move || with_ctrl(|c| c.fs_deliver(&name, res)));
                });
            }
            Sheet::Restore { path, parts, .. } => {
                let (path, parts) = (path.clone(), *parts);
                let gh = self.sync_configured();
                spawn_background(move || {
                    let res = vfs::read(&path).map_err(|e| e.to_string()).and_then(|bytes| {
                        let b = backup::parse(&bytes)?;
                        let r = backup::restore_files(&base, &b, parts, &|_| gh)?;
                        Ok((b, r))
                    });
                    let _ = slint::invoke_from_event_loop(move || with_ctrl(|c| c.fs_restored(parts, res)));
                });
            }
        }
        self.fs_refresh();
    }

    fn fs_deliver(&mut self, name: &str, res: Result<Vec<u8>, String>) {
        match res {
            Ok(bytes) => {
                if let Some(fs) = self.fsheet.as_mut() {
                    fs.busy = false;
                }
                self.fs_close(false);
                self.deliver_file(name, &bytes);
            }
            Err(e) => {
                if let Some(fs) = self.fsheet.as_mut() {
                    fs.busy = false;
                }
                self.fs_refresh();
                self.toast(format!("File non creato: {e}"));
            }
        }
    }

    fn fs_restored(&mut self, parts: Parts, res: Result<(backup::Backup, backup::Restored), String>) {
        let (b, mut r) = match res {
            Ok(x) => x,
            Err(e) => {
                if let Some(fs) = self.fsheet.as_mut() {
                    fs.busy = false;
                }
                self.fs_refresh();
                self.toast(format!("Ripristino non riuscito: {e}"));
                return;
            }
        };
        // preferenze, profilo, gruppi e storico: sullo stato in memoria dell'app
        let base = self.store.base.clone();
        match backup::restore_profile(&base, &b, parts, &mut self.groups, &mut self.study_log) {
            Ok(p) => {
                if p.groups_added > 0 {
                    let _ = self.groups.save(&base);
                }
                self.agenda = prep_core::agenda::Agenda::load(&base);
                if p.days_added > 0 {
                    let _ = self.study_log.save(&base);
                }
                r.settings = p.settings;
                r.identity = p.identity;
                r.groups_added = p.groups_added;
                r.days_added = p.days_added;
                r.token_cleared = p.token_cleared;
            }
            Err(e) => self.toast(format!("Preferenze non ripristinate: {e}")),
        }
        if let Some(fs) = self.fsheet.as_mut() {
            fs.busy = false;
        }
        self.fs_close(false);
        // esami nuovi o aggiornati, progressi aggiunti: si ricarica tutto
        if let Some(reg) = prep_core::exams::Registry::load(&base) {
            self.exams = reg;
        }
        let active = self.exams.active.clone();
        if !active.is_empty() && self.store.root != prep_core::exams::dir(&base, &active) {
            self.open_exam(&active);
        } else {
            self.reload_content();
            self.reload_progress();
            self.refresh_all();
        }
        self.refresh_exams();
        if r.settings || r.identity {
            self.load_settings_into_ui();
            self.apply_theme();
        }
        self.refresh_settings_info();
        if self.p2p.as_ref().is_some_and(|p| p.started) {
            self.with_engine(Sess::Sync, |e, c| e.exams_changed(c));
        }
        let mut done = Vec::new();
        if !r.exams.is_empty() {
            done.push(plural(r.exams.len(), "esame", "esami"));
        }
        if parts.progress {
            done.push(format!("{} di progressi", plural(r.progress_added, "file", "file")));
        }
        if r.settings {
            done.push("preferenze".into());
        }
        if r.identity {
            done.push("profilo".into());
        }
        let mut msg =
            format!("Ripristinati: {}", if done.is_empty() { "niente di nuovo".into() } else { done.join(", ") });
        if r.identity || r.groups_added > 0 {
            msg.push_str(". Riapri l'app per ricollegarti a gruppi e dispositivi.");
        }
        if r.token_cleared {
            msg.push_str(" Il token di GitHub va reinserito.");
        }
        self.toast(msg);
    }
}
