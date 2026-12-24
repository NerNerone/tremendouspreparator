//! Lettore dei libri.

use super::*;

/// Capitoli della guida ai contenuti (Markdown incluso nell'app).
const GUIDE: &[(&str, &str)] = &[
    ("guida/00-con-l-ai.md", include_str!("../../assets/guida/00-con-l-ai.md")),
    ("guida/01-panoramica.md", include_str!("../../assets/guida/01-panoramica.md")),
    ("guida/02-esame.md", include_str!("../../assets/guida/02-esame.md")),
    ("guida/03-quiz.md", include_str!("../../assets/guida/03-quiz.md")),
    ("guida/04-flashcard.md", include_str!("../../assets/guida/04-flashcard.md")),
    ("guida/05-libri.md", include_str!("../../assets/guida/05-libri.md")),
    ("guida/06-dai-pdf.md", include_str!("../../assets/guida/06-dai-pdf.md")),
    ("guida/07-importare.md", include_str!("../../assets/guida/07-importare.md")),
    ("guida/08-prompt.md", include_str!("../../assets/guida/08-prompt.md")),
    ("guida/09-strumenti.md", include_str!("../../assets/guida/09-strumenti.md")),
    ("guida/10-andamento.md", include_str!("../../assets/guida/10-andamento.md")),
];

const GUIDE_TITLE: &str = "Guida ai contenuti";

/// Istruzioni in testa alla guida quando la si copia per un'AI.
const LLM_HEAD: &str = "# Istruzioni per te (AI)

Sei un assistente che prepara contenuti di studio per l'app Tremendous Preparator: quiz, flashcard e libri di un esame, in file JSON e Markdown che l'app importa. Qui sotto trovi la guida completa ai formati e i prompt di lavoro.

IL MIO COMPITO PER TE: [scrivi qui cosa vuoi, per esempio: correggi il testo OCR allegato (prompt 8.5); crea content/syllabus.json dal programma allegato (8.1); scrivi 30 domande con note su ogni risposta dal capitolo allegato (8.2); crea le flashcard (8.4); verifica il file di domande allegato (8.3); ricrea la figura allegata in SVG (8.6)]

MATERIALE ALLEGATO: [elenca i file che alleghi o incolli dopo questa guida; allega anche il tuo syllabus.json se esiste già]

REGOLE OBBLIGATORIE (valgono più di qualunque altra indicazione, anche dei singoli prompt):
1. Fonte unica: usa SOLO il materiale allegato. Non aggiungere fatti, numeri, esempi, citazioni o pagine che non ci sono. Le tue conoscenze servono solo a controllare e correggere, mai ad aggiungere contenuti.
2. Niente invenzioni: se manca qualcosa che serve (un dato, un argomento, una pagina illeggibile) scrivi [MANCA: cosa] nel punto giusto o chiedimelo; non tirare a indovinare.
3. Formato esatto: rispetta alla lettera campi, nomi, tipi e struttura della guida. Non aggiungere né togliere campi. JSON valido: virgolette doppie, nessun commento, nessuna virgola finale, UTF-8.
4. Risposta: solo i file richiesti, uno per blocco di codice, con il percorso del file (es. content/questions/fis-cinematica.json) sulla riga subito prima del blocco. Nessun altro testo, tranne l'elenco finale dei dubbi.
5. Id: nel formato della guida, stabili, mai ripetuti; argomenti (topic) presi solo dal syllabus. Non cambiare mai gli id che ti do.
6. Correttezza: per ogni domanda risolvi tu il quesito PRIMA di scrivere la chiave; una sola opzione corretta; ricontrolla calcoli, unità di misura e ordini di grandezza.
7. Lingua: italiano corretto (grammatica, accenti, punteggiatura), terminologia della materia, simboli e unità corrette (m/s², 10⁻³, °C).
8. Testi da correggere: correggi senza riassumere, togliere o riordinare; mantieni i segnaposto <!-- p. N -->.
9. Blocchi: al massimo 30 domande o carte per risposta; poi fermati e chiedimi se continuare, riprendendo la numerazione.
10. Alla fine scrivi «DUBBI:» con l'elenco di chiavi incerte, passaggi illeggibili, argomenti non assegnabili e ogni [MANCA]. Se non ce ne sono, scrivi «DUBBI: nessuno».

# Guida ai formati
";

/// Tutta la guida in un solo testo da incollare in una chat con un'AI.
pub(super) fn guide_for_llm() -> String {
    let mut out = String::from(LLM_HEAD);
    for (_, text) in GUIDE.iter().filter(|(f, _)| !f.contains("00-")) {
        out.push('\n');
        out.push_str(text.trim());
        out.push('\n');
    }
    out
}

/// Formula di MathJax: i glifi (Computer Modern) hanno aste sottilissime e, senza l'hinting che
/// ha il testo, su uno schermo a scala 1 escono grigi e sfocati. Un filo di contorno dello stesso
/// colore li rende pieni e netti come il testo intorno (MathJax scrive `stroke-width="0"`). Sugli
/// schermi densi (telefoni) sono già netti: il contorno cala con la densità.
fn math_svg(svg: Vec<u8>, scale_factor: f32) -> Vec<u8> {
    // in millesimi di em, come i tracciati di MathJax
    let w = 12.0 / scale_factor.max(1.0);
    match String::from_utf8(svg) {
        Ok(s) => s.replacen("stroke-width=\"0\"", &format!("stroke-width=\"{w:.1}\""), 1).into_bytes(),
        Err(e) => e.into_bytes(),
    }
}

impl Ctrl {
    // ---------- libri ----------

    pub(super) fn read_book_bytes(&self, path: &str) -> Option<Vec<u8>> {
        if !prep_core::pack::in_pack(path) {
            return None;
        }
        if let Some(b) = self.store.read_mirror(path) {
            return Some(b);
        }
        #[cfg(all(debug_assertions, not(target_os = "android"), not(target_arch = "wasm32")))]
        {
            // solo sviluppo desktop: legge dal checkout del repository (comunque confinato da in_pack)
            if let Ok(b) = vfs::read(std::path::Path::new(path)) {
                return Some(b);
            }
        }
        // copia inclusa nell'app (versione offline)
        crate::bundled::BUNDLED_BOOKS.iter().find(|(p, _)| *p == path).map(|(_, b)| b.to_vec())
    }

    /// Figura di una domanda o flashcard: solo un SVG del pacchetto, senza rimandi a file esterni.
    pub(super) fn figure_image(&self, path: &str) -> Option<slint::Image> {
        if !prep_core::model::is_figure_path(path) {
            return None;
        }
        self.read_book_bytes(path)
            .filter(|svg| prep_core::contents::safe_svg(svg))
            .and_then(|svg| slint::Image::load_from_svg_data(&svg).ok())
    }

    pub(super) fn read_book_file(&self, path: &str) -> Option<String> {
        String::from_utf8(self.read_book_bytes(path)?).ok()
    }

    pub(super) fn build_reader(&self, book_id: &str) -> Option<Reader> {
        let book = self.content.book(book_id)?;
        let mut entries = Vec::new();
        for ch in &book.chapters {
            let Some(text) = self.read_book_file(&ch.file) else {
                continue;
            };
            let (blocks, rich) = markdown::parse_rich(&text);
            let (blocks, rich) = (Rc::new(blocks), Rc::new(rich));
            for sec in markdown::sections(&blocks) {
                // argomenti della sezione (rimando preciso del pacchetto), altrimenti del capitolo
                let num = sec.title.split_whitespace().next().unwrap_or("");
                let topics = ch
                    .sections
                    .iter()
                    .find(|x| x.section == sec.title || (!x.section.is_empty() && x.section == num))
                    .map(|x| x.topics.clone())
                    .unwrap_or_else(|| ch.topics.clone());
                entries.push(ReaderEntry {
                    chapter: ch.title.clone(),
                    topics,
                    blocks: blocks.clone(),
                    rich: rich.clone(),
                    section: sec,
                    file: ch.file.clone(),
                });
            }
        }
        if entries.is_empty() {
            return None;
        }
        let return_page = self.ui().global::<AppState>().get_page();
        Some(Reader { title: book.title.clone(), entries, pos: 0, return_page })
    }

    /// «Guida ai contenuti»: capitoli inclusi nell'app, letti nel lettore dei libri.
    pub(super) fn open_guide(&mut self) {
        let mut entries = Vec::new();
        for (file, text) in GUIDE {
            let (blocks, rich) = markdown::parse_rich(text);
            let (blocks, rich) = (Rc::new(blocks), Rc::new(rich));
            let chapter = blocks
                .iter()
                .find_map(|b| match b {
                    Block::Heading { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            for sec in markdown::sections(&blocks) {
                entries.push(ReaderEntry {
                    chapter: chapter.clone(),
                    topics: vec![],
                    blocks: blocks.clone(),
                    rich: rich.clone(),
                    section: sec,
                    file: file.to_string(),
                });
            }
        }
        let return_page = self.ui().global::<AppState>().get_page();
        self.reader = Some(Reader { title: GUIDE_TITLE.into(), entries, pos: 0, return_page });
        // si apre sulla prima pagina (il percorso con l'AI), non sull'indice
        self.ui().global::<AppState>().set_rd_toc_visible(false);
        self.render_reader();
        self.set_page(P_READER);
    }

    /// Lettore del libro del rimando, già sulla sezione (o all'inizio del capitolo).
    pub(super) fn reader_at(&self, r: &BookRef) -> Option<Reader> {
        let mut reader = self.build_reader(&r.book)?;
        let in_file: Vec<usize> =
            reader.entries.iter().enumerate().filter(|(_, e)| e.file == r.file).map(|(i, _)| i).collect();
        let &first = in_file.first()?;
        let secs: Vec<Section> = in_file.iter().map(|&i| reader.entries[i].section.clone()).collect();
        reader.pos = markdown::find_section(&secs, &r.section, r.page).map(|k| in_file[k]).unwrap_or(first);
        Some(reader)
    }

    pub(super) fn open_ref(&mut self, r: Option<BookRef>) {
        let Some(r) = r else { return };
        // capitolo che non c'è nel pacchetto: il libro dall'inizio, come prima
        let Some(reader) = self.reader_at(&r).or_else(|| self.build_reader(&r.book)) else {
            self.toast("Libro non disponibile");
            return;
        };
        self.reader = Some(reader);
        self.ui().global::<AppState>().set_rd_toc_visible(false);
        self.render_reader();
        self.show_reader();
    }

    /// Le sezioni dei libri su un argomento, una per libro: prima quelle indicate sezione per
    /// sezione in `books.json`, altrimenti l'inizio del capitolo che tratta l'argomento.
    pub(super) fn topic_refs(&self, topic: &str) -> Vec<(BookRef, Reader)> {
        let mut out = Vec::new();
        for b in &self.content.books {
            let by_section = b.chapters.iter().find_map(|ch| {
                ch.sections.iter().find(|s| s.topics.iter().any(|t| t == topic)).map(|s| (ch, s.section.clone()))
            });
            let found = by_section.or_else(|| {
                b.chapters.iter().find(|ch| ch.topics.iter().any(|t| t == topic)).map(|ch| (ch, String::new()))
            });
            let Some((ch, section)) = found else { continue };
            let r = BookRef { book: b.id.clone(), file: ch.file.clone(), section, page: None };
            if let Some(reader) = self.reader_at(&r) {
                out.push((r, reader));
            }
            if out.len() >= 4 {
                break;
            }
        }
        out
    }

    /// Il formulario dell'unità dell'argomento (`content/formulari/<unità>.md`), aperto sulla
    /// sezione dell'argomento; senza file, una pagina con le flashcard dell'argomento e gli
    /// strumenti della materia. `None` se non c'è né l'uno né l'altro.
    pub(super) fn formulario_reader(&self, topic: &str) -> Option<Reader> {
        use prep_core::formulario;
        let unit = self.content.unit_of_topic(topic)?;
        let name = self.content.topic(topic).map(|t| t.name.clone()).unwrap_or_default();
        let path = formulario::path(&unit.id);
        let text = match self.read_book_file(&path) {
            Some(t) => t,
            None => {
                let cards: Vec<(&str, &str)> = self
                    .content
                    .cards
                    .iter()
                    .filter(|c| c.topic == topic)
                    .map(|c| (c.front.as_str(), c.back.as_str()))
                    .collect();
                if cards.is_empty() {
                    return None;
                }
                let tools = self.subject_tools(self.content.subject_of_topic(topic));
                let tools: Vec<&str> = tools.iter().map(|t| t.label.as_str()).collect();
                formulario::fallback(&name, &cards, &tools)
            }
        };
        let (blocks, rich) = markdown::parse_rich(&text);
        let (blocks, rich) = (Rc::new(blocks), Rc::new(rich));
        let secs = markdown::sections(&blocks);
        if secs.is_empty() {
            return None;
        }
        let pos = formulario::topic_section(&secs, topic, &name);
        let chapter = format!("Unità {} · {}", unit.n, unit.name);
        let entries = secs
            .into_iter()
            .map(|sec| {
                let topics = unit
                    .topics
                    .iter()
                    .filter(|t| sec.level == 2 && formulario::heading_is(&sec.title, &t.id, &t.name))
                    .map(|t| t.id.clone())
                    .collect();
                ReaderEntry {
                    chapter: chapter.clone(),
                    topics,
                    blocks: blocks.clone(),
                    rich: rich.clone(),
                    section: sec,
                    file: path.clone(),
                }
            })
            .collect();
        let return_page = self.ui().global::<AppState>().get_page();
        Some(Reader { title: format!("Formulario · {}", unit.name), entries, pos, return_page })
    }

    /// Quale formulario c'è per l'argomento: 0 nessuno, 1 quello dell'unità, 2 le flashcard.
    pub(super) fn formulario_kind(&self, topic: &str) -> i32 {
        let Some(unit) = self.content.unit_of_topic(topic) else { return 0 };
        if self.read_book_file(&prep_core::formulario::path(&unit.id)).is_some() {
            1
        } else if self.content.cards.iter().any(|c| c.topic == topic) {
            2
        } else {
            0
        }
    }

    /// Apre il formulario dell'argomento (accanto al quiz su schermo largo).
    pub(super) fn open_formulario(&mut self, topic: &str) {
        match self.formulario_reader(topic) {
            Some(r) => {
                self.reader = Some(r);
                self.ui().global::<AppState>().set_rd_toc_visible(false);
                self.render_reader();
                self.show_reader();
            }
            None => self.toast("Nessun formulario per questo argomento"),
        }
    }

    /// Formulario dalla pagina dell'unità: dal primo argomento sotto il 30%, o dal primo che ne ha uno.
    pub(super) fn unit_formulario(&mut self) {
        let Some(u) = self.content.unit(&self.unit_id) else { return };
        let mut topics: Vec<String> =
            u.topics.iter().map(|t| t.id.clone()).filter(|t| self.formulario_kind(t) > 0).collect();
        // prima gli argomenti sotto il 30% (l'ordine dell'unità resta)
        topics.sort_by_key(|t| self.topic_mastery(t) >= prep_core::select::FIRST_PASS_BELOW);
        match topics.first().cloned() {
            Some(t) => self.open_formulario(&t),
            None => self.toast("Nessun formulario per questa unità"),
        }
    }

    /// Formulario della domanda in corso nel quiz.
    pub(super) fn quiz_formulario(&mut self) {
        let Some(t) = self.quiz.as_ref().and_then(|q| q.questions.get(q.idx)).map(|x| x.topic.clone()) else {
            return;
        };
        self.open_formulario(&t);
    }

    /// Padronanza mostrata di un argomento (0 se mai studiato).
    pub(super) fn topic_mastery(&self, topic: &str) -> f64 {
        self.progress
            .subjects
            .iter()
            .flat_map(|s| s.units.iter())
            .flat_map(|u| u.topics.iter())
            .find(|t| t.id == topic)
            .map_or(0.0, |t| t.mastery)
    }

    /// «Leggi» nella pagina dell'unità: il libro alla sezione che tratta il primo argomento
    /// dell'unità (prima i rimandi sezione per sezione, poi l'inizio del capitolo), non dalla
    /// prima pagina del libro.
    pub(super) fn unit_read(&mut self) {
        let topics: Vec<String> = self
            .content
            .unit(&self.unit_id)
            .map(|u| u.topics.iter().map(|t| t.id.clone()).collect())
            .unwrap_or_default();
        let refs: Vec<BookRef> = topics.iter().flat_map(|t| self.topic_refs(t)).map(|(r, _)| r).collect();
        let best = refs.iter().find(|r| !r.section.is_empty()).or(refs.first()).cloned();
        match best {
            Some(r) => self.open_ref(Some(r)),
            None => {
                // nessun capitolo registrato per l'unità: il primo libro della materia
                let sid = topics.first().and_then(|t| self.content.subject_of_topic(t)).map(|s| s.id.clone());
                match self.content.books.iter().find(|b| Some(&b.subject) == sid.as_ref()).map(|b| b.id.clone()) {
                    Some(id) => self.open_book(&id),
                    None => self.toast("Nessun libro per questa unità"),
                }
            }
        }
    }

    pub(super) fn open_book(&mut self, id: &str) {
        match self.build_reader(id) {
            Some(r) => {
                self.reader = Some(r);
                self.ui().global::<AppState>().set_rd_toc_visible(true);
                self.render_reader();
                self.show_reader();
            }
            None => self.toast("Libro non disponibile"),
        }
    }

    pub(super) fn render_reader(&mut self) {
        let Some(r) = &self.reader else { return };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let e = &r.entries[r.pos];
        // cambiando sezione il visore di una formula si chiude
        st.set_rd_math_open(false);
        let title = if e.section.title == "Inizio" { e.chapter.clone() } else { e.section.title.clone() };
        st.set_rd_book(ss(&r.title));
        st.set_rd_title(ss(&title));
        st.set_rd_page_label(ss(e.section.page.map(|p| format!("p. {p}")).unwrap_or_default()));
        // Traguardo: posizione nel libro, capitolo sopra il titolo, quiz sull'argomento
        let n = r.entries.len().max(1);
        st.set_rd_frac((r.pos + 1) as f32 / n as f32);
        st.set_rd_pos_label(ss(format!(
            "sezione {} di {}{}",
            r.pos + 1,
            n,
            e.section.page.map(|p| format!(" · p. {p}")).unwrap_or_default()
        )));
        st.set_rd_eyebrow(ss(if e.chapter != title { e.chapter.to_uppercase() } else { String::new() }));
        let topic = e.topics.iter().find(|t| self.content.topic(t).is_some()).cloned().unwrap_or_default();
        let num = title.split_whitespace().next().unwrap_or("");
        st.set_rd_quiz_label(ss(if num.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            format!("Quiz su {}", num.trim_end_matches('.'))
        } else {
            "Quiz".to_string()
        }));
        // aperto da un quiz: niente «Quiz su …», ci si torna con Indietro
        st.set_rd_topic(ss(if r.return_page == P_QUIZ { String::new() } else { topic }));
        // guida: il riquadro «copia tutto per un'AI» e gli strumenti PDF sulla prima pagina
        st.set_rd_llm_card(r.title == GUIDE_TITLE && r.pos == 0);
        let mut blocks: Vec<BlockVM> = Vec::new();
        for (at, b) in (e.section.start..).zip(&e.blocks[e.section.start..e.section.end]) {
            if let Block::Table(rows) = b {
                let (rows, widths) = prep_core::markdown::table_columns(rows);
                for (k, row) in rows.iter().enumerate() {
                    blocks.push(BlockVM {
                        kind: 9,
                        text: ss(""),
                        level: if k == 0 { 1 } else { 0 },
                        label: ss(""),
                        cells: model(row.iter().map(ss).collect()),
                        widths: model(widths.clone()),
                        img: Default::default(),
                        ..Default::default()
                    });
                }
                continue;
            }
            if let Block::Figure { alt, src } = b {
                // figura del libro: SVG a colori su fondo chiaro (blocca <image href> esterni verso file locali)
                let img = self
                    .read_book_bytes(src)
                    .filter(|svg| prep_core::contents::safe_svg(svg))
                    .and_then(|svg| slint::Image::load_from_svg_data(&svg).ok());
                blocks.push(BlockVM {
                    kind: if img.is_some() { 12 } else { 7 },
                    text: ss(alt),
                    level: 0,
                    label: ss(""),
                    cells: model(vec![]),
                    widths: model(vec![]),
                    img: img.unwrap_or_default(),
                    ..Default::default()
                });
                continue;
            }
            if let Block::Math(tex) = b {
                let img = self
                    .read_book_bytes(&latex::math_path(tex))
                    .filter(|svg| prep_core::contents::safe_svg(svg))
                    .and_then(|svg| {
                        slint::Image::load_from_svg_data(&math_svg(svg, self.ui().window().scale_factor())).ok()
                    });
                blocks.push(BlockVM {
                    kind: if img.is_some() { 10 } else { 11 },
                    text: ss(latex::convert(tex)),
                    level: 0,
                    label: ss(""),
                    cells: model(vec![]),
                    widths: model(vec![]),
                    img: img.unwrap_or_default(),
                    ..Default::default()
                });
                continue;
            }
            blocks.push({
                let (kind, text, level, label) = match b {
                    Block::Heading { level, text } => (0, text.clone(), *level as i32, String::new()),
                    Block::Para(t) => (1, t.clone(), 0, String::new()),
                    Block::Bullet { depth, text } => (2, text.clone(), *depth as i32, String::new()),
                    Block::Numbered { label, text } => (3, text.clone(), 0, label.clone()),
                    Block::Quote(t) => (4, t.clone(), 0, String::new()),
                    Block::Mono(t) => (5, t.clone(), 0, String::new()),
                    Block::Page(p) => (6, format!("p. {p}"), 0, String::new()),
                    Block::Image(a) => (7, a.clone(), 0, String::new()),
                    Block::Rule => (8, String::new(), 0, String::new()),
                    Block::Table(_) | Block::Math(_) | Block::Figure { .. } => unreachable!(),
                };
                let rich = e
                    .rich
                    .binary_search_by_key(&at, |x| x.0)
                    .ok()
                    .and_then(|k| slint::StyledText::from_markdown(&e.rich[k].1).ok());
                BlockVM {
                    kind,
                    text: ss(text),
                    level,
                    label: ss(label),
                    cells: model(vec![]),
                    widths: model(vec![]),
                    img: Default::default(),
                    has_rich: rich.is_some(),
                    rich: rich.unwrap_or_default(),
                }
            });
        }
        st.set_rd_blocks(model(blocks));
        st.set_rd_has_prev(r.pos > 0);
        st.set_rd_has_next(r.pos + 1 < r.entries.len());
        let toc: Vec<TocVM> = r
            .entries
            .iter()
            .enumerate()
            .map(|(i, x)| TocVM {
                idx: i as i32,
                title: ss(if x.section.title == "Inizio" { x.chapter.clone() } else { x.section.title.clone() }),
                level: x.section.level as i32,
                page: ss(x.section.page.map(|p| format!("p. {p}")).unwrap_or_default()),
                current: i == r.pos,
            })
            .collect();
        st.set_rd_toc(model(toc));
        st.set_rd_scroll(0.0);
    }

    /// Ogni secondo: conta il tempo nel lettore (pagina o riquadro accanto al quiz) se l'app è in
    /// primo piano e il libro si è mosso negli ultimi [`READ_IDLE`]. Intanto il cronometro della
    /// domanda o della flashcard è fermo: lo stesso tempo non conta due volte.
    pub(super) fn reading_tick(&mut self) {
        let now = Instant::now();
        let last = self.read_last.replace(now);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let shown = self.reader.as_ref().filter(|_| st.get_page() == P_READER || st.get_side_study() == P_READER);
        let Some(r) = shown.filter(|_| !self.read_hidden) else {
            self.read_key = None;
            if !self.reading_pending.is_empty() {
                self.reading_flush();
                // chiuso il libro: «teoria ✓» e primo passo degli obiettivi
                self.refresh_goals();
            }
            return;
        };
        let key = (r.pos, st.get_rd_scroll() as i32);
        if self.read_key != Some(key) {
            self.read_key = Some(key);
            self.read_active = now;
        }
        if now.duration_since(self.read_active) > READ_IDLE {
            return;
        }
        let Some(last) = last else { return };
        let dt = now.duration_since(last).min(Duration::from_secs(3));
        let topics = r.entries.get(r.pos).map(|e| e.topics.clone()).unwrap_or_default();
        if let Some(q) = &mut self.quiz {
            q.shown_at = (q.shown_at + dt).min(now);
        }
        if let Some(c) = &mut self.cards {
            c.shown_at = (c.shown_at + dt).min(now);
        }
        self.read_frac += dt.as_secs_f64();
        let whole = self.read_frac.floor();
        self.read_frac -= whole;
        self.reading_pending.add(Local::now().date_naive(), &topics, whole as u32);
        if self.reading_pending.days.values().map(|d| d.secs).sum::<u32>() >= 30 {
            self.reading_flush();
        }
    }

    /// Scrive su disco la lettura in sospeso e aggiorna la barra di oggi e il promemoria.
    pub(super) fn reading_flush(&mut self) {
        if self.reading_pending.is_empty() {
            return;
        }
        let today = Local::now().date_naive();
        let mut log = prep_core::reading::ReadingLog::load(&self.store.root);
        log.merge(&std::mem::take(&mut self.reading_pending));
        log.prune(today);
        let _ = log.save(&self.store.root);
        self.refresh_today_time();
        self.write_reminder();
    }

    /// Lettura dei libri, compresa quella non ancora scritta.
    pub(super) fn readings(&self) -> prep_core::reading::ReadingLog {
        let mut log = prep_core::reading::ReadingLog::load(&self.store.root);
        log.merge(&self.reading_pending);
        log
    }

    pub(super) fn reader_goto(&mut self, k: usize) {
        if let Some(r) = &mut self.reader {
            if k < r.entries.len() {
                r.pos = k;
            }
        }
        self.ui().global::<AppState>().set_rd_toc_visible(false);
        self.render_reader();
    }

    /// Durante un quiz o le flashcard su schermo largo libri e strumenti si aprono nel riquadro
    /// accanto: il quiz resta dov'è.
    pub(super) fn beside_now(&self) -> bool {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.get_wide_window() && matches!(st.get_page(), P_QUIZ | P_CARDS)
    }

    fn show_reader(&mut self) {
        if self.beside_now() {
            self.ui().global::<AppState>().set_side_study(P_READER);
        } else {
            self.set_page(P_READER);
        }
    }

    /// Riquadro accanto al quiz: libri e strumenti della materia della domanda (o della carta).
    pub(super) fn side_study_open(&mut self) {
        let topic = match (&self.quiz, &self.cards) {
            (Some(q), _) if self.ui().global::<AppState>().get_page() == P_QUIZ => {
                q.questions.get(q.idx).map(|x| x.topic.clone())
            }
            (_, Some(c)) => c.queue.get(c.idx).and_then(|id| self.content.card(id)).map(|x| x.topic.clone()),
            _ => None,
        };
        let cur = self.ui().global::<AppState>().get_current_subject().to_string();
        let subject = topic
            .as_deref()
            .and_then(|t| self.content.subject_of_topic(t))
            .or_else(|| self.content.subject(&cur))
            .cloned();
        let sid = subject.as_ref().map(|s| s.id.clone()).unwrap_or_default();
        let books: Vec<BookVM> = self
            .content
            .books
            .iter()
            .filter(|b| b.subject == sid)
            .map(|b| BookVM {
                id: ss(&b.id),
                title: ss(&b.title),
                author: ss(&b.author),
                chapters: b.chapters.len() as i32,
                available: b.chapters.iter().any(|c| self.read_book_file(&c.file).is_some()),
            })
            .collect();
        let tools = self.subject_tools(subject.as_ref());
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_side_subject(ss(subject.as_ref().map(|s| s.name.as_str()).unwrap_or("")));
        st.set_side_books(model(books));
        st.set_side_tools(model(tools));
        st.set_side_study(0);
    }

    pub(super) fn current_question_ref(&self) -> Option<BookRef> {
        let q = self.quiz.as_ref()?;
        let question = &q.questions[q.idx];
        self.content.resolve_ref(question.book_ref.as_ref(), &question.topic)
    }
}
