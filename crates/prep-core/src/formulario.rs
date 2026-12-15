//! Formulario per unità: `content/formulari/<id unità>.md`, un file markdown per unità con le
//! formule e i termini da tenere sott'occhio, diviso per argomento con un titolo `##` per
//! argomento (il nome dell'argomento, o il suo id seguito da quello che si vuole). Il testo prima
//! del primo `##` vale per tutta l'unità. Le formule a blocco `$$…$$` si impaginano come nei
//! libri (`tools/mathsvg.mjs` scrive gli SVG in `books/_math/`).
//!
//! Senza file l'app ne compone uno con le flashcard dell'argomento ([`fallback`]).

use crate::answer::normalize;
use crate::markdown::{self, Block};
use crate::model::Unit;

/// Cartella dei formulari nel pacchetto.
pub const DIR: &str = "content/formulari/";

/// Percorso del formulario di un'unità.
pub fn path(unit: &str) -> String {
    format!("{DIR}{unit}.md")
}

/// L'id dell'unità di un percorso di formulario (`content/formulari/<id>.md`, niente
/// sottocartelle, id fatto di minuscole, cifre e trattini).
pub fn unit_of_path(path: &str) -> Option<&str> {
    let id = path.strip_prefix(DIR)?.strip_suffix(".md")?;
    let ok = !id.is_empty()
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.starts_with('-');
    ok.then_some(id)
}

/// Un titolo `##` è dell'argomento se è il suo nome (senza badare a maiuscole, accenti e
/// punteggiatura ai bordi) o se comincia con il suo id.
pub fn heading_is(heading: &str, topic_id: &str, topic_name: &str) -> bool {
    let h = heading.trim();
    let starts_with_id = h
        .strip_prefix(topic_id)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(|c: char| !c.is_ascii_alphanumeric() && c != '-'));
    starts_with_id || normalize(h) == normalize(topic_name)
}

/// I titoli `##` del formulario (il livello degli argomenti).
fn topic_headings(blocks: &[Block]) -> Vec<&str> {
    blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading { level: 2, text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Indice della sezione dell'argomento tra quelle di [`markdown::sections`] (o la prima, se il
/// formulario non ha un titolo per l'argomento).
pub fn topic_section(secs: &[markdown::Section], topic_id: &str, topic_name: &str) -> usize {
    secs.iter().position(|s| s.level == 2 && heading_is(&s.title, topic_id, topic_name)).unwrap_or(0)
}

/// Avvisi di `prep check` su un formulario: file di un'unità che non c'è, titoli `##` che non
/// corrispondono a nessun argomento dell'unità, formulario vuoto.
pub fn check(path: &str, md: &str, unit: Option<&Unit>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(id) = unit_of_path(path) else {
        out.push(format!("{path}: nome non valido (serve content/formulari/<id unità>.md)"));
        return out;
    };
    let Some(unit) = unit else {
        out.push(format!("{path}: nessuna unità «{id}» nel syllabus"));
        return out;
    };
    let blocks = markdown::parse(md);
    if blocks.iter().all(|b| matches!(b, Block::Heading { .. } | Block::Rule | Block::Page(_))) {
        out.push(format!("{path}: formulario vuoto"));
    }
    for h in topic_headings(&blocks) {
        if !unit.topics.iter().any(|t| heading_is(h, &t.id, &t.name)) {
            out.push(format!(
                "{path}: il titolo «{h}» non è un argomento di {id} (usa il nome dell'argomento o il suo id)"
            ));
        }
    }
    out
}

/// Formulario di ripiego per un argomento senza file: le sue flashcard (fronte in grassetto,
/// retro sotto) e, se ci sono, gli strumenti della materia da aprire.
pub fn fallback(topic_name: &str, cards: &[(&str, &str)], tools: &[&str]) -> String {
    let mut md = format!("## {topic_name}\n\n");
    if cards.is_empty() {
        md.push_str("Nessun formulario per questa unità e nessuna flashcard sull'argomento.\n\n");
    }
    for (front, back) in cards {
        let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        md.push_str(&format!("- **{}** — {}\n", one(front), one(back)));
    }
    if !tools.is_empty() {
        md.push_str(&format!("\nStrumenti della materia: {}.\n", tools.join(", ")));
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Topic;

    fn unit() -> Unit {
        serde_json::from_value(serde_json::json!({
            "id": "fis-u2", "n": 2, "name": "Cinematica",
            "topics": [ { "id": "fis-u2-t1", "name": "Moto rettilineo uniforme" },
                        { "id": "fis-u2-t2", "name": "Caduta libera" } ]
        }))
        .unwrap()
    }

    #[test]
    fn paths_and_units() {
        assert_eq!(path("fis-u2"), "content/formulari/fis-u2.md");
        assert_eq!(unit_of_path("content/formulari/fis-u2.md"), Some("fis-u2"));
        assert_eq!(unit_of_path("content/formulari/a/b.md"), None);
        assert_eq!(unit_of_path("content/formulari/../x.md"), None);
        assert_eq!(unit_of_path("content/formulari/Fis.md"), None);
        assert_eq!(unit_of_path("content/formulari/fis-u2.json"), None);
    }

    #[test]
    fn headings_match_name_or_id() {
        let t = Topic { id: "fis-u2-t1".into(), name: "Moto rettilineo uniforme".into() };
        assert!(heading_is("Moto rettilineo uniforme", &t.id, &t.name));
        assert!(heading_is("  moto rettilìneo UNIFORME: ", &t.id, &t.name));
        assert!(heading_is("fis-u2-t1 · Moto uniforme", &t.id, &t.name));
        assert!(heading_is("fis-u2-t1", &t.id, &t.name));
        // fis-u2-t10 non è fis-u2-t1
        assert!(!heading_is("fis-u2-t10 Altro", &t.id, &t.name));
        assert!(!heading_is("Caduta libera", &t.id, &t.name));
    }

    #[test]
    fn section_of_topic_and_checks() {
        let md = "# Formulario\n\nCostanti: $g = 9{,}81$ m/s².\n\n## Moto rettilineo uniforme\n\n$$s = s_0 + v t$$\n\n## fis-u2-t2 caduta\n\n$$v = g t$$\n\n## Attrito\n\n- niente\n";
        let blocks = markdown::parse(md);
        let secs = markdown::sections(&blocks);
        let u = unit();
        let i = topic_section(&secs, "fis-u2-t2", "Caduta libera");
        assert_eq!(secs[i].title, "fis-u2-t2 caduta");
        let j = topic_section(&secs, "fis-u2-t1", "Moto rettilineo uniforme");
        assert_eq!(secs[j].title, "Moto rettilineo uniforme");
        // argomento senza titolo: dall'inizio
        assert_eq!(topic_section(&secs, "fis-u2-t9", "Altro"), 0);
        let w = check("content/formulari/fis-u2.md", md, Some(&u));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("«Attrito»"));
        assert!(check("content/formulari/fis-u9.md", md, None)[0].contains("nessuna unità"));
        assert!(check("content/formulari/fis-u2.md", "# Solo titolo\n", Some(&u))[0].contains("vuoto"));
    }

    #[test]
    fn fallback_lists_cards_and_tools() {
        let md = fallback("Caduta libera", &[("Accelerazione di gravità", "g ≈ 9,81\nm/s²")], &["Calcolatrice"]);
        assert!(md.starts_with("## Caduta libera"));
        assert!(md.contains("- **Accelerazione di gravità** — g ≈ 9,81 m/s²"));
        assert!(md.contains("Strumenti della materia: Calcolatrice."));
        let b = markdown::parse(&md);
        assert!(matches!(b[0], Block::Heading { level: 2, .. }));
        assert!(fallback("X", &[], &[]).contains("Nessun formulario"));
    }
}
