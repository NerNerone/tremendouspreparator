//! Parser markdown minimale per il lettore dei libri.
//! Riconosce titoli, paragrafi, elenchi, citazioni, codice/tabelle, immagini e i
//! segnaposto di pagina `<!-- p. 123 -->` inseriti durante la conversione dei PDF.

use crate::answer::normalize;
use crate::latex;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading {
        level: u8,
        text: String,
    },
    Para(String),
    Bullet {
        depth: u8,
        text: String,
    },
    Numbered {
        label: String,
        text: String,
    },
    Quote(String),
    /// codice: testo a larghezza fissa
    Mono(String),
    /// tabella: righe di celle (la prima è l'intestazione)
    Table(Vec<Vec<String>>),
    /// formula a blocco (`$$…$$`): sorgente LaTeX
    Math(String),
    /// immagine senza file (solo didascalia)
    Image(String),
    /// figura SVG del libro: didascalia e percorso nel repository (`books/…/fig/x.svg`)
    Figure {
        alt: String,
        src: String,
    },
    Page(u32),
    Rule,
}

/// Riquadri in stile GitHub (`> [!NOTE] Titolo`): resta il titolo, o un nome italiano se manca.
fn callout_title(s: &str) -> String {
    let Some(rest) = s.strip_prefix("[!") else { return s.to_string() };
    let Some((kind, title)) = rest.split_once(']') else { return s.to_string() };
    let title = title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    match kind.to_ascii_uppercase().as_str() {
        "NOTE" => "Nota",
        "TIP" => "Suggerimento",
        "IMPORTANT" => "Importante",
        "WARNING" => "Attenzione",
        "CAUTION" => "Cautela",
        _ => kind,
    }
    .to_string()
}

/// Pulizia della formattazione inline (la UI mostra testo semplice).
pub fn inline(s: &str) -> String {
    // prima le formule (così `*` e `_` dentro il LaTeX non vengono toccati)
    let s = latex::render_inline(s);
    // a capo HTML (usati nelle celle delle tabelle)
    let s = s.replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n");
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut next_close: Option<usize> = None;
    let mut no_more_close = false;
    let mut next_paren: Option<usize> = None;
    let mut no_more_paren = false;
    while i < chars.len() {
        let c = chars[i];
        // ![alt](url) e [testo](url)
        if c == '!' && chars.get(i + 1) == Some(&'[') {
            i += 1;
            continue;
        }
        if c == '[' && !no_more_close {
            let close = match next_close {
                Some(p) if p >= i => Some(p),
                _ => {
                    let found = chars[i..].iter().position(|&x| x == ']').map(|p| p + i);
                    if found.is_none() {
                        no_more_close = true;
                    }
                    next_close = found;
                    found
                }
            };
            if let Some(close) = close {
                if chars.get(close + 1) == Some(&'(') && !no_more_paren {
                    let end = match next_paren {
                        Some(p) if p >= close => Some(p),
                        _ => {
                            let found = chars[close..].iter().position(|&x| x == ')').map(|p| p + close);
                            if found.is_none() {
                                no_more_paren = true;
                            }
                            next_paren = found;
                            found
                        }
                    };
                    if let Some(end) = end {
                        out.extend(&chars[i + 1..close]);
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        if c == '*' || c == '`' || (c == '_' && chars.get(i + 1) == Some(&'_')) {
            i += if c == '_' { 2 } else { 1 };
            continue;
        }
        if c == '\\' && i + 1 < chars.len() {
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn page_marker(line: &str) -> Option<u32> {
    let t = line.trim();
    let inner = t.strip_prefix("<!--")?.strip_suffix("-->")?.trim();
    let rest = inner
        .strip_prefix("p.")
        .or_else(|| inner.strip_prefix("pag."))
        .or_else(|| inner.strip_prefix("page"))
        .or_else(|| inner.strip_prefix("p"))?;
    rest.trim().parse().ok()
}

/// Colonne di una tabella da mostrare: righe completate allo stesso numero di celle e larghezza
/// di ogni colonna (frazioni che sommano a 1), uguale per tutte le righe, così i dati restano
/// incolonnati anche con celle vuote o testi lunghi. Una colonna vale quanto il suo testo più
/// lungo (con un tetto, perché va a capo) ma mai meno della parola più lunga.
pub fn table_columns(rows: &[Vec<String>]) -> (Vec<Vec<String>>, Vec<f32>) {
    const MAX_TABLE_COLS: usize = 64;
    const MAX_TABLE_CELLS: usize = 20_000;
    let n = rows.iter().map(Vec::len).max().unwrap_or(0).min(MAX_TABLE_COLS);
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let max_rows = (MAX_TABLE_CELLS / n).max(1);
    let padded: Vec<Vec<String>> = rows
        .iter()
        .take(max_rows)
        .map(|r| {
            let mut r: Vec<String> = r.iter().take(n).cloned().collect();
            r.resize(n, String::new());
            r
        })
        .collect();
    let weights: Vec<f32> = (0..n)
        .map(|j| {
            let (mut text, mut word) = (0usize, 0usize);
            for r in &padded {
                let c = &r[j];
                text = text.max(c.chars().count());
                word = word.max(c.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(0));
            }
            // radice: le colonne lunghe vanno a capo, quelle brevi non si schiacciano
            (text.min(80) as f32).sqrt().max(word.min(16) as f32 * 0.7).max(1.5)
        })
        .collect();
    let sum: f32 = weights.iter().sum();
    (padded, weights.iter().map(|w| w / sum).collect())
}

/// Grassetto e corsivo di un testo, per il lettore: markdown ridotto a `**…**` e `*…*`, con
/// tutto il resto reso letterale. `None` se non c'è niente da evidenziare (basta il testo semplice).
fn emphasis(raw: &str) -> Option<String> {
    const B: char = '\u{E000}';
    const I: char = '\u{E001}';
    let c: Vec<char> = raw.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(c.len());
    // dove sono finite in `out` le aperture ancora senza chiusura
    let (mut bold, mut italic): (Option<usize>, Option<usize>) = (None, None);
    // dentro formule `$…$` e codice gli asterischi non sono enfasi
    let (mut math, mut code, mut found) = (false, false, false);
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '\\' if i + 1 < c.len() => {
                out.extend([c[i], c[i + 1]]);
                i += 2;
                continue;
            }
            '$' if !code => {
                // `$$…$$` in mezzo al paragrafo è un solo delimitatore
                if c.get(i + 1) == Some(&'$') {
                    math = !math;
                    out.extend(['$', '$']);
                    i += 2;
                    continue;
                }
                math = !math;
            }
            '`' if !math => code = !code,
            '*' if !math && !code => {
                let double = c.get(i + 1) == Some(&'*');
                let n = if double { 2 } else { 1 };
                let (open, mark) = if double { (&mut bold, B) } else { (&mut italic, I) };
                let before = i.checked_sub(1).map(|k| c[k]);
                let after = c.get(i + n).copied();
                if open.is_some() && before.is_some_and(|x| !x.is_whitespace()) {
                    *open = None;
                    out.push(mark);
                    found = true;
                } else if open.is_none() && after.is_some_and(|x| !x.is_whitespace()) {
                    *open = Some(out.len());
                    out.push(mark);
                }
                i += n;
                continue;
            }
            _ => {}
        }
        out.push(c[i]);
        i += 1;
    }
    if !found {
        return None;
    }
    // aperture rimaste sole: via (nel testo semplice gli asterischi non ci sono comunque)
    let mut lone: Vec<usize> = [bold, italic].into_iter().flatten().collect();
    lone.sort_unstable();
    for k in lone.into_iter().rev() {
        out.remove(k);
    }
    let marked: Vec<char> = inline(&out.into_iter().collect::<String>()).trim().chars().collect();
    if marked.contains(&'\n') {
        return None;
    }
    // le regole di CommonMark sui delimitatori: se non tornano, meglio il testo semplice che
    // degli asterischi in vista
    let punct = |x: char| !x.is_alphanumeric() && !x.is_whitespace();
    let (mut bold_open, mut italic_open) = (false, false);
    let mut i = 0;
    while i < marked.len() {
        if marked[i] != B && marked[i] != I {
            i += 1;
            continue;
        }
        let start = i;
        let (mut opens, mut closes) = (false, false);
        while i < marked.len() && (marked[i] == B || marked[i] == I) {
            let open = if marked[i] == B { &mut bold_open } else { &mut italic_open };
            if *open {
                closes = true;
            } else {
                opens = true;
            }
            *open = !*open;
            i += 1;
        }
        // due gruppi attaccati (`**a****b**`): CommonMark li leggerebbe come asterischi veri
        if opens && closes {
            return None;
        }
        let prev = start.checked_sub(1).map(|k| marked[k]);
        let next = marked.get(i).copied();
        let edge = |x: Option<char>| x.is_none_or(|x| x.is_whitespace() || punct(x));
        let left = next.is_some_and(|x| !x.is_whitespace() && (!punct(x) || edge(prev)));
        let right = prev.is_some_and(|x| !x.is_whitespace() && (!punct(x) || edge(next)));
        if (opens && !left) || (closes && !right) {
            return None;
        }
    }
    // qualcosa è rimasto aperto, o togliendo i segni non torna il testo semplice: meglio questo
    let senza: String = marked.iter().filter(|x| !matches!(**x, B | I)).collect();
    if bold_open || italic_open || senza != inline(raw).trim() {
        return None;
    }
    let mut md = String::new();
    for x in marked {
        match x {
            B => md.push_str("**"),
            I => md.push('*'),
            x if x.is_ascii_punctuation() => md.extend(['\\', x]),
            x => md.push(x),
        }
    }
    Some(md)
}

pub fn parse(md: &str) -> Vec<Block> {
    parse_rich(md).0
}

/// Come `parse`, più il testo con grassetto e corsivo dei blocchi che ne hanno (indice del blocco).
pub fn parse_rich(md: &str) -> (Vec<Block>, Vec<(usize, String)>) {
    let mut rich: Vec<(usize, String)> = Vec::new();
    let mut blocks = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut mono: Option<Vec<String>> = None;
    let mut math: Option<Vec<String>> = None;
    let mut table: Vec<String> = Vec::new();
    let note = |rich: &mut Vec<(usize, String)>, at: usize, raw: &str| {
        if let Some(r) = emphasis(raw) {
            rich.push((at, r));
        }
    };
    let flush_para = |para: &mut Vec<String>, blocks: &mut Vec<Block>, rich: &mut Vec<(usize, String)>| {
        if !para.is_empty() {
            let joined = para.join(" ");
            note(rich, blocks.len(), &joined);
            blocks.push(Block::Para(inline(&joined)));
            para.clear();
        }
    };
    let flush_table = |table: &mut Vec<String>, blocks: &mut Vec<Block>| {
        if !table.is_empty() {
            let rows: Vec<Vec<String>> = table
                .iter()
                .filter(|r| !r.chars().all(|c| "|-: ".contains(c)))
                .map(|r| r.trim().trim_matches('|').split('|').map(|c| inline(c.trim())).collect())
                .collect();
            blocks.push(Block::Table(rows));
            table.clear();
        }
    };
    for raw in md.lines() {
        let line = raw.trim_end();
        if let Some(m) = math.as_mut() {
            // chiusa da «$$» da solo o in fondo all'ultima riga («\end{matrix}$$»)
            if let Some(last) = line.trim().strip_suffix("$$") {
                if !last.trim().is_empty() {
                    m.push(last.trim().to_string());
                }
                blocks.push(Block::Math(m.join(" ").trim().to_string()));
                math = None;
            } else {
                m.push(line.trim().to_string());
            }
            continue;
        }
        if let Some(code) = mono.as_mut() {
            if line.trim_start().starts_with("```") {
                blocks.push(Block::Mono(code.join("\n")));
                mono = None;
            } else {
                code.push(line.to_string());
            }
            continue;
        }
        let t = line.trim_start();
        if t.starts_with('|') {
            flush_para(&mut para, &mut blocks, &mut rich);
            table.push(t.to_string());
            continue;
        } else {
            flush_table(&mut table, &mut blocks);
        }
        if t.is_empty() {
            flush_para(&mut para, &mut blocks, &mut rich);
            continue;
        }
        if let Some(p) = page_marker(t) {
            flush_para(&mut para, &mut blocks, &mut rich);
            blocks.push(Block::Page(p));
            continue;
        }
        if t.starts_with("<!--") {
            continue;
        }
        if let Some(inner) = t.strip_prefix("$$").and_then(|x| x.strip_suffix("$$")) {
            if !inner.contains("$$") && !inner.trim().is_empty() {
                flush_para(&mut para, &mut blocks, &mut rich);
                blocks.push(Block::Math(inner.trim().to_string()));
                continue;
            }
        }
        if t == "$$" || (t.starts_with("$$") && !t[2..].contains("$$")) {
            // formula su più righe (anche con la prima riga attaccata: «$$\begin{matrix}»)
            flush_para(&mut para, &mut blocks, &mut rich);
            mono = None;
            let first = t[2..].trim();
            math = Some(if first.is_empty() { Vec::new() } else { vec![first.to_string()] });
            continue;
        }
        if t.starts_with("```") {
            flush_para(&mut para, &mut blocks, &mut rich);
            mono = Some(Vec::new());
            continue;
        }
        let hashes = t.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && t.chars().nth(hashes) == Some(' ') {
            flush_para(&mut para, &mut blocks, &mut rich);
            blocks.push(Block::Heading { level: hashes as u8, text: inline(t[hashes..].trim()) });
            continue;
        }
        if t == "---" || t == "***" || t == "___" {
            flush_para(&mut para, &mut blocks, &mut rich);
            blocks.push(Block::Rule);
            continue;
        }
        if let Some(rest) = t.strip_prefix("![") {
            flush_para(&mut para, &mut blocks, &mut rich);
            let alt = rest.split(']').next().unwrap_or("").to_string();
            let src =
                rest.split_once("](").map(|(_, s)| s.trim_end_matches(')').trim().to_string()).unwrap_or_default();
            if src.ends_with(".svg") {
                blocks.push(Block::Figure { alt: inline(&alt), src });
            } else {
                blocks.push(Block::Image(inline(&alt)));
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("> ").or_else(|| t.strip_prefix('>')) {
            flush_para(&mut para, &mut blocks, &mut rich);
            let title = callout_title(rest.trim());
            note(&mut rich, blocks.len(), &title);
            blocks.push(Block::Quote(inline(&title)));
            continue;
        }
        let indent = (line.len() - t.len()) as u8 / 2;
        if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
            flush_para(&mut para, &mut blocks, &mut rich);
            note(&mut rich, blocks.len(), rest.trim());
            blocks.push(Block::Bullet { depth: indent.min(3), text: inline(rest.trim()) });
            continue;
        }
        let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 && digits < 4 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") ")) {
            flush_para(&mut para, &mut blocks, &mut rich);
            note(&mut rich, blocks.len(), t[digits + 2..].trim());
            blocks.push(Block::Numbered { label: t[..=digits].to_string(), text: inline(t[digits + 2..].trim()) });
            continue;
        }
        para.push(t.to_string());
    }
    if let Some(code) = mono {
        blocks.push(Block::Mono(code.join("\n")));
    }
    flush_table(&mut table, &mut blocks);
    flush_para(&mut para, &mut blocks, &mut rich);
    (blocks, rich)
}

#[derive(Debug, Clone)]
pub struct Section {
    pub title: String,
    pub level: u8,
    /// indici [start, end) nei blocchi
    pub start: usize,
    pub end: usize,
    /// pagina del libro all'inizio della sezione
    pub page: Option<u32>,
}

/// Divide i blocchi in sezioni ai titoli di livello ≤ 3. Il testo prima del primo
/// titolo diventa una sezione "Inizio".
pub fn sections(blocks: &[Block]) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let mut page: Option<u32> = None;
    let mut cur: Option<Section> = None;
    for (i, b) in blocks.iter().enumerate() {
        match b {
            Block::Page(p) => page = Some(*p),
            Block::Heading { level, text } if *level <= 3 => {
                if let Some(mut s) = cur.take() {
                    s.end = i;
                    if s.end > s.start {
                        out.push(s);
                    }
                }
                // se il segnaposto di pagina segue subito il titolo, usa quello
                let next_page = match blocks.get(i + 1) {
                    Some(Block::Page(p)) => Some(*p),
                    _ => page,
                };
                cur = Some(Section { title: text.clone(), level: *level, start: i, end: i, page: next_page });
            }
            _ => {
                if cur.is_none() {
                    cur = Some(Section { title: "Inizio".into(), level: 1, start: i, end: i, page });
                }
            }
        }
    }
    if let Some(mut s) = cur {
        s.end = blocks.len();
        if s.end > s.start {
            out.push(s);
        }
    }
    out
}

/// Trova la sezione: titolo uguale (normalizzato), poi titolo che inizia con il testo
/// cercato (es. "9.3"), poi titolo che lo contiene; altrimenti la sezione che contiene `page`.
pub fn find_section(secs: &[Section], query: &str, page: Option<u32>) -> Option<usize> {
    let q = normalize(query);
    if !q.is_empty() {
        let norm: Vec<String> = secs.iter().map(|s| normalize(&s.title)).collect();
        if let Some(i) = norm.iter().position(|t| *t == q) {
            return Some(i);
        }
        if let Some(i) = norm.iter().position(|t| t.starts_with(&q)) {
            return Some(i);
        }
        if let Some(i) = norm.iter().position(|t| t.contains(&q)) {
            return Some(i);
        }
    }
    let p = page?;
    secs.iter().rposition(|s| s.page.is_some_and(|sp| sp <= p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grassetto_e_corsivo() {
        let (blocks, rich) =
            parse_rich("Testo **grasso** e *corsivo*.\n\n- un **punto** (1*2)\n1. *a*, $c^*$\n\nliscio");
        assert_eq!(blocks, parse("Testo **grasso** e *corsivo*.\n\n- un **punto** (1*2)\n1. *a*, $c^*$\n\nliscio"));
        let md: Vec<(usize, &str)> = rich.iter().map(|(i, s)| (*i, s.as_str())).collect();
        assert_eq!(md[0], (0, "Testo **grasso** e *corsivo*\\."));
        assert_eq!(md[1].0, 1);
        assert!(md[1].1.starts_with("un **punto** "), "{}", md[1].1);
        assert_eq!(md[2].0, 2);
        assert_eq!(md.len(), 3);
        // niente enfasi: asterischi soli, moltiplicazioni, formule
        for plain in ["a * b * c", "2*3", "$x^*$ e $y^*$", "solo **aperto", "`**codice**`"] {
            assert_eq!(emphasis(plain), None, "{plain}");
        }
        // gruppi attaccati e aperture rimaste sole dopo un link: testo semplice, non asterischi
        for plain in ["**a****b**", "**a**a****b**è**è", "**vedi [qui](http://x/**a) c"] {
            assert_eq!(emphasis(plain), None, "{plain}");
        }
        // le formule `$$…$$` in mezzo al paragrafo non cambiano
        let f = emphasis("$$\\psi^* \\psi$$ e $$a^*$$ **g**");
        assert!(f.is_none_or(|s| s.ends_with("**g**")), "formula");
    }

    #[test]
    fn table_columns_align_and_pad() {
        let rows = vec![
            vec!["NUMERO QUANTICO".to_string(), "VALORE".into(), "INFORMAZIONE QUALITATIVA".into()],
            vec!["n".into(), "1 → ∞".into(), "Dimensioni dell'orbitale".into()],
            vec!["".into(), "".into()],
        ];
        let (p, w) = table_columns(&rows);
        assert!(p.iter().all(|r| r.len() == 3));
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        assert!(w[2] > w[1], "la colonna più lunga è più larga");
        assert!(w.iter().all(|x| *x > 0.1));
        assert_eq!(table_columns(&[]).1.len(), 0);
    }

    const MD: &str = "<!-- p. 240 -->\n# 9 Fluidi\nIntro **forte**.\n\n## 9.3 Teorema di Bernoulli\n<!-- p. 245 -->\nTesto [link](http://x) e `codice`.\n- punto\n1. primo\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";

    #[test]
    fn math_blocks() {
        let b = parse(
            "Testo $v = \\frac{s}{t}$ ok\n\n$$ \\frac{1}{p} + \\frac{1}{q} = \\frac{1}{f} $$\n$$\nE = mc^2\n$$\n",
        );
        assert_eq!(b[0], Block::Para("Testo v = s/t ok".into()));
        assert_eq!(b[1], Block::Math("\\frac{1}{p} + \\frac{1}{q} = \\frac{1}{f}".into()));
        assert_eq!(b[2], Block::Math("E = mc^2".into()));
        let m = parse("$$\\begin{matrix}\nH \\\\\nR-C-OH\n\\end{matrix}$$\n\ndopo\n");
        assert_eq!(m[0], Block::Math("\\begin{matrix} H \\\\ R-C-OH \\end{matrix}".into()));
        assert_eq!(m[1], Block::Para("dopo".into()));
    }

    #[test]
    fn parse_and_sections() {
        let b = parse(MD);
        assert_eq!(b[0], Block::Page(240));
        assert!(b.contains(&Block::Para("Intro forte.".into())));
        assert!(b.contains(&Block::Para("Testo link e codice.".into())));
        assert!(b.contains(&Block::Table(vec![vec!["a".into(), "b".into()], vec!["1".into(), "2".into()]])));
        let s = sections(&b);
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].page, Some(245));
        assert_eq!(find_section(&s, "9.3", None), Some(1));
        assert_eq!(find_section(&s, "Teorema di bernoulli", None), Some(1));
        assert_eq!(find_section(&s, "", Some(246)), Some(1));
        assert_eq!(find_section(&s, "", Some(241)), Some(0));
    }

    #[test]
    fn figures_breaks_and_callouts() {
        assert_eq!(inline("riga<br>accanto"), "riga\naccanto");
        let b = parse("![Figura 1: atomo](books/x/fig/1.svg)\n![Figura 2: solo testo]()\n> [!WARNING] ATTENZIONE\n> testo\n\n> [!TIP]\n");
        assert_eq!(b[0], Block::Figure { alt: "Figura 1: atomo".into(), src: "books/x/fig/1.svg".into() });
        assert_eq!(b[1], Block::Image("Figura 2: solo testo".into()));
        assert_eq!(b[2], Block::Quote("ATTENZIONE".into()));
        assert_eq!(b[3], Block::Quote("testo".into()));
        assert_eq!(b[4], Block::Quote("Suggerimento".into()));
    }
}
