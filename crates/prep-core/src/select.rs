//! Scelta delle domande per allenamento, ripasso e simulazione d'esame.

use crate::content::Content;
use crate::model::{ExamRules, QKind, Question};
use crate::progress::{strength, History};
use crate::srs;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    All,
    Subject(String),
    Unit(String),
    Topic(String),
}

impl Scope {
    pub fn matches(&self, content: &Content, topic: &str) -> bool {
        match self {
            Scope::All => true,
            Scope::Topic(t) => t == topic,
            Scope::Unit(u) => content.unit_of_topic(topic).is_some_and(|x| &x.id == u),
            Scope::Subject(s) => content.subject_of_topic(topic).is_some_and(|x| &x.id == s),
        }
    }
}

fn priority(h: &History, id: &str) -> f64 {
    let jitter = fastrand::f64() * 0.5;
    // lacune («Non lo so», «Non lo sapevo»): prima di tutto il resto
    if crate::progress::last_gap(h, id) {
        return jitter - 0.5;
    }
    if h.flagged.contains(id) {
        return jitter;
    }
    if h.last_wrong.contains(id) {
        return 1.0 + jitter;
    }
    match h.questions.get(id) {
        None => 2.0 + jitter,
        Some(a) => 3.0 + strength(a) * 2.0 + jitter,
    }
}

/// Dopo tanti errori di fila, la domanda dopo è più semplice (vedi [`easier`]).
pub const STUCK: usize = 3;

/// Una domanda più semplice di `q` sullo stesso argomento, che non sia tra quelle in `used`: la
/// meno difficile, e a pari difficoltà una mai vista prima di una già fatta.
pub fn easier(content: &Content, h: &History, q: &Question, used: &[String]) -> Option<String> {
    content
        .questions
        .iter()
        .filter(|x| x.topic == q.topic && x.difficulty < q.difficulty && !used.contains(&x.id))
        .min_by_key(|x| (x.difficulty, h.questions.contains_key(&x.id)))
        .map(|x| x.id.clone())
}

/// Allenamento: soprattutto mai viste e, in minor parte, sbagliate o insicure (vedi
/// [`practice_where`]).
pub fn practice(content: &Content, h: &History, scope: &Scope, n: usize) -> Vec<String> {
    practice_where(content, h, |q| scope.matches(content, &q.topic), n)
}

/// Parte di un allenamento data alle domande da rivedere (sbagliate o insicure); il resto va
/// alle mai viste.
pub const WEAK_SHARE: f64 = 0.3;

/// Come [`practice`], ma con un filtro qualsiasi (quiz personalizzato: materie, unità, fonti, tipo).
/// Circa 7 su 10 mai viste e 3 su 10 sbagliate o insicure (prima le insicure); se un gruppo non
/// basta l'altro completa. Le domande già fatte giuste tornano solo quando mai viste e da
/// rivedere sono finite, prima le più deboli.
pub fn practice_where(content: &Content, h: &History, keep: impl Fn(&Question) -> bool, n: usize) -> Vec<String> {
    let mut new: Vec<&Question> = Vec::new();
    let mut weak: Vec<(f64, &Question)> = Vec::new();
    let mut old: Vec<(f64, &Question)> = Vec::new();
    for q in content.questions.iter().filter(|q| keep(q)) {
        if h.flagged.contains(&q.id) || h.last_wrong.contains(&q.id) {
            weak.push((priority(h, &q.id), q));
        } else if h.questions.contains_key(&q.id) {
            old.push((priority(h, &q.id), q));
        } else {
            new.push(q);
        }
    }
    weak.sort_by(|a, b| a.0.total_cmp(&b.0));
    old.sort_by(|a, b| a.0.total_cmp(&b.0));
    fastrand::shuffle(&mut new);
    first_pass_order(content, h, &mut new);
    let want_weak = ((n as f64 * WEAK_SHARE).round() as usize).min(weak.len());
    let want_new = n.saturating_sub(want_weak).min(new.len());
    let mut out: Vec<String> = weak.iter().take(want_weak).map(|(_, q)| q.id.clone()).collect();
    out.extend(new.iter().take(want_new).map(|q| q.id.clone()));
    // mai viste finite: altre da rivedere, poi le già giuste più deboli
    let rest = weak.iter().skip(want_weak).chain(old.iter()).map(|(_, q)| q.id.clone());
    out.extend(rest.take(n.saturating_sub(out.len())));
    fastrand::shuffle(&mut out);
    out
}

/// Sotto questa padronanza un argomento è «al primo giro»: le mai viste seguono `source_priority`.
pub const FIRST_PASS_BELOW: f64 = 0.3;
const FIRST_PASS_JITTER: f64 = 0.3;

/// Primo giro in stile esame: se il syllabus ha `exam.source_priority`, ordina le mai viste degli
/// argomenti sotto il 30% di padronanza per peso della fonte (`(1 − w) + jitter` con jitter 0..0,3:
/// le fonti con `w` alto prima, quelle vicine si mescolano); quelle degli altri argomenti restano in
/// ordine casuale, sparse sullo stesso intervallo.
fn first_pass_order(content: &Content, h: &History, new: &mut [&Question]) {
    let rules = &content.syllabus().exam;
    if rules.source_priority.is_empty() || new.is_empty() {
        return;
    }
    let mastery = crate::progress::auto_mastery(content, h);
    let mut keyed: Vec<(f64, &Question)> = new
        .iter()
        .map(|q| {
            let m = mastery.get(&q.topic).copied().unwrap_or(0.0);
            let key = if m < FIRST_PASS_BELOW {
                (1.0 - rules.source_weight(q)) + fastrand::f64() * FIRST_PASS_JITTER
            } else {
                fastrand::f64() * (1.0 + FIRST_PASS_JITTER)
            };
            (key, *q)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (slot, (_, q)) in new.iter_mut().zip(keyed) {
        *slot = q;
    }
}

/// Ripasso distanziato di un argomento: circa 2/3 domande già viste (prima insicure,
/// sbagliate e più deboli) e il resto mai viste, mescolate.
pub fn spaced(content: &Content, h: &History, topic: &str, n: usize) -> Vec<String> {
    let mut old: Vec<(f64, &Question)> = Vec::new();
    let mut new: Vec<&Question> = Vec::new();
    for q in content.questions.iter().filter(|q| q.topic == topic) {
        if h.questions.contains_key(&q.id) || h.flagged.contains(&q.id) {
            old.push((priority(h, &q.id), q));
        } else {
            new.push(q);
        }
    }
    old.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    fastrand::shuffle(&mut new);
    first_pass_order(content, h, &mut new);
    let want_old = (n * 2).div_ceil(3).min(old.len());
    let mut out: Vec<String> = old.iter().take(want_old).map(|(_, q)| q.id.clone()).collect();
    out.extend(new.iter().take(n - out.len()).map(|q| q.id.clone()));
    // se mancano domande nuove, completa con altre già viste
    for (_, q) in old.iter().skip(want_old) {
        if out.len() >= n {
            break;
        }
        out.push(q.id.clone());
    }
    fastrand::shuffle(&mut out);
    out
}

/// Ripasso: solo domande segnalate come insicure o sbagliate l'ultima volta.
pub fn review(content: &Content, h: &History, scope: &Scope, n: usize) -> Vec<String> {
    let mut pool: Vec<(f64, &Question)> = content
        .questions
        .iter()
        .filter(|q| scope.matches(content, &q.topic))
        .filter(|q| h.flagged.contains(&q.id) || h.last_wrong.contains(&q.id))
        .map(|q| (priority(h, &q.id), q))
        .collect();
    pool.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    pool.into_iter().take(n).map(|(_, q)| q.id.clone()).collect()
}

/// ripartizione col metodo dei resti più grandi
pub(crate) fn apportion(weights: &[f64], total: usize) -> Vec<usize> {
    let sum: f64 = weights.iter().sum();
    if sum <= 0.0 || weights.is_empty() {
        return vec![0; weights.len()];
    }
    let exact: Vec<f64> = weights.iter().map(|w| w / sum * total as f64).collect();
    let mut base: Vec<usize> = exact.iter().map(|x| x.floor() as usize).collect();
    let mut rest = total - base.iter().sum::<usize>();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|&a, &b| (exact[b] - exact[b].floor()).partial_cmp(&(exact[a] - exact[a].floor())).unwrap());
    for i in order {
        if rest == 0 {
            break;
        }
        base[i] += 1;
        rest -= 1;
    }
    base
}

fn pick_kind(content: &Content, subject: &str, rules_n: usize, kind: QKind, p: &SimPick) -> Vec<String> {
    let Some(sub) = content.subject(subject) else {
        return vec![];
    };
    // peso dell'unità per questo tipo: quello scelto per la prova (vedi `simweights`) o quello
    // del pacchetto
    let weight = |u: &crate::model::Unit| {
        p.weights.map_or(u.pkg_weight(kind), |w| w.for_kind(kind).get(&u.id).copied().unwrap_or(0.0))
    };
    // con pesi scelti, peso 0 = unità esclusa (niente domande nemmeno per completare)
    let excluded = |u: &crate::model::Unit| p.weights.is_some() && weight(u) <= 0.0;
    let weights: Vec<f64> = sub.units.iter().map(weight).collect();
    let quotas = apportion(&weights, rules_n);
    let mut chosen: Vec<String> = Vec::new();
    let mut leftovers: Vec<String> = Vec::new();
    for (unit, quota) in sub.units.iter().zip(quotas) {
        if excluded(unit) {
            continue;
        }
        let mut pool: Vec<String> = content
            .questions_in_unit(unit)
            .filter(|q| q.kind == kind && (p.allowed)(q))
            .map(|q| q.id.clone())
            .collect();
        order_pool(&mut pool, p);
        let take = quota.min(pool.len());
        chosen.extend(pool.drain(..take));
        leftovers.extend(pool);
    }
    order_pool(&mut leftovers, p);
    leftovers.reverse();
    while chosen.len() < rules_n {
        match leftovers.pop() {
            Some(x) => chosen.push(x),
            None => break,
        }
    }
    if p.fill_others {
        // dalle altre fonti: prima le mai viste. Con `prefer_unseen` sostituiscono anche le già
        // viste scelte sopra, finché ce ne sono
        let mut others: Vec<String> = sub
            .units
            .iter()
            .filter(|u| !excluded(u))
            .flat_map(|u| content.questions_in_unit(u))
            .filter(|q| q.kind == kind && !(p.allowed)(q))
            .map(|q| q.id.clone())
            .collect();
        fastrand::shuffle(&mut others);
        others.sort_by_key(|id| (p.seen)(id));
        others.reverse();
        if p.prefer_unseen {
            for slot in chosen.iter_mut().filter(|id| (p.seen)(id)) {
                match others.last() {
                    Some(o) if !(p.seen)(o) => *slot = others.pop().unwrap_or_default(),
                    _ => break,
                }
            }
        }
        while chosen.len() < rules_n {
            match others.pop() {
                Some(x) => chosen.push(x),
                None => break,
            }
        }
    }
    // ordine del syllabus (unità crescente), come in un compito reale
    chosen.sort_by_key(|id| {
        content.question(id).and_then(|q| content.unit_of_topic(&q.topic)).map(|u| u.n).unwrap_or(99)
    });
    chosen
}

/// Simulazione: 21 risposta multipla + 10 completamento, ripartite per CFU.
pub fn exam(content: &Content, subject: &str, rules: &ExamRules) -> Vec<String> {
    let all = |_: &Question| true;
    let never = |_: &str| false;
    exam_from(
        content,
        subject,
        rules,
        &SimPick { allowed: &all, seen: &never, prefer_unseen: false, fill_others: false, weights: None },
    )
}

/// Da dove pesca una simulazione: le fonti accese, le domande già viste, e cosa fare se con
/// quelle fonti non bastano.
pub struct SimPick<'a> {
    pub allowed: &'a dyn Fn(&Question) -> bool,
    pub seen: &'a dyn Fn(&str) -> bool,
    /// prima le domande mai viste (dentro le fonti accese)
    pub prefer_unseen: bool,
    /// se le fonti accese non bastano (o con `prefer_unseen` ne restano solo di già viste):
    /// completa con le altre fonti, prima le mai viste; altrimenti la prova è più corta
    pub fill_others: bool,
    /// peso di ogni unità per tipo di domanda (vedi [`crate::simweights`]); `None`: quelli del
    /// pacchetto
    pub weights: Option<&'a crate::simweights::Weights>,
}

/// Simulazione con le fonti scelte (vedi [`SimPick`]).
pub fn exam_from(content: &Content, subject: &str, rules: &ExamRules, p: &SimPick) -> Vec<String> {
    let mut v = pick_kind(content, subject, rules.mcq, QKind::Mcq, p);
    v.extend(pick_kind(content, subject, rules.fill, QKind::Fill, p));
    v
}

/// Mescola e, con `prefer_unseen`, mette prima le mai viste.
fn order_pool(pool: &mut [String], p: &SimPick) {
    fastrand::shuffle(pool);
    if p.prefer_unseen {
        pool.sort_by_key(|id| (p.seen)(id));
    }
}

/// Flashcard: prima quelle scadute (le più in ritardo), poi nuove.
pub fn flashcards(
    content: &Content,
    h: &History,
    scope: &Scope,
    now: DateTime<Utc>,
    max: usize,
    max_new: usize,
) -> Vec<String> {
    let mut due: Vec<(DateTime<Utc>, String)> = Vec::new();
    let mut new: Vec<String> = Vec::new();
    for c in content.cards.iter().filter(|c| scope.matches(content, &c.topic)) {
        match h.cards.get(&c.id).and_then(|r| srs::replay(r)) {
            Some(st) if st.due <= now => due.push((st.due, c.id.clone())),
            Some(_) => {}
            None => new.push(c.id.clone()),
        }
    }
    due.sort();
    let mut out: Vec<String> = due.into_iter().map(|(_, id)| id).take(max).collect();
    let room = max.saturating_sub(out.len()).min(max_new);
    out.extend(new.into_iter().take(room));
    out
}

/// Carte già studiate e non ancora in scadenza («in ripasso»): restano ripassabili quando si
/// vuole, in ordine di scadenza (prima quelle che tornerebbero prima).
pub fn learned_cards(content: &Content, h: &History, scope: &Scope, now: DateTime<Utc>, max: usize) -> Vec<String> {
    let mut v: Vec<(DateTime<Utc>, String)> = content
        .cards
        .iter()
        .filter(|c| scope.matches(content, &c.topic))
        .filter_map(|c| {
            h.cards.get(&c.id).and_then(|r| srs::replay(r)).filter(|st| st.due > now).map(|st| (st.due, c.id.clone()))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, id)| id).take(max).collect()
}

pub fn count_learned(content: &Content, h: &History, scope: &Scope, now: DateTime<Utc>) -> usize {
    learned_cards(content, h, scope, now, usize::MAX).len()
}

pub fn count_due(content: &Content, h: &History, scope: &Scope, now: DateTime<Utc>) -> (usize, usize) {
    let mut due = 0;
    let mut new = 0;
    for c in content.cards.iter().filter(|c| scope.matches(content, &c.topic)) {
        match h.cards.get(&c.id).and_then(|r| srs::replay(r)) {
            Some(st) if st.due <= now => due += 1,
            Some(_) => {}
            None => new += 1,
        }
    }
    (due, new)
}

#[cfg(test)]
mod tests {
    #[test]
    fn easier_question_on_the_same_topic() {
        let syl = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/esempio/content/syllabus.json"
        ))
        .unwrap();
        let q = |id: &str, topic: &str, d: u8| {
            format!(
                r#"{{"id":"{id}","topic":"{topic}","type":"mcq","text":"?","options":["x","y"],"answer":0,"difficulty":{d}}}"#
            )
        };
        let qs = [
            q("hard", "mat-u1-t1", 3),
            q("mid", "mat-u1-t1", 2),
            q("easy", "mat-u1-t1", 1),
            q("easy2", "mat-u1-t1", 1),
            q("other", "mat-u1-t2", 1),
        ];
        let file = format!(r#"{{"schema":1,"questions":[{}]}}"#, qs.join(","));
        let c = crate::content::Content::from_files([
            ("content/syllabus.json", syl.as_str()),
            ("content/questions/t.json", file.as_str()),
        ]);
        let mut h = crate::progress::History::default();
        h.questions.insert("easy".into(), vec![Default::default()]);
        let hard = c.question("hard").unwrap();
        let used = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        // la mai vista prima di quella già fatta
        assert_eq!(super::easier(&c, &h, hard, &used(&["hard"])).as_deref(), Some("easy2"));
        assert_eq!(super::easier(&c, &h, hard, &used(&["easy", "easy2"])).as_deref(), Some("mid"));
        // già la più semplice: niente, mai un altro argomento
        assert_eq!(super::easier(&c, &h, c.question("easy").unwrap(), &[]), None);
    }

    #[test]
    fn practice_prefers_unseen_then_some_wrong_or_unsure_before_old_right_ones() {
        use crate::progress::{Attempt, History};
        let syl = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/esempio/content/syllabus.json"
        ))
        .unwrap();
        // 20 domande: n0..n6 mai viste, w0..w4 sbagliate, f0..f2 insicure, r0..r4 già giuste
        let mut ids: Vec<String> = Vec::new();
        for (p, k) in [("n", 7), ("w", 5), ("f", 3), ("r", 5)] {
            ids.extend((0..k).map(|i| format!("{p}{i}")));
        }
        let qs: Vec<String> = ids
            .iter()
            .map(|id| {
                format!(r#"{{"id":"{id}","topic":"mat-u1-t1","type":"mcq","text":"?","options":["x","y"],"answer":0}}"#)
            })
            .collect();
        let file = format!(r#"{{"schema":1,"questions":[{}]}}"#, qs.join(","));
        let c = crate::content::Content::from_files([
            ("content/syllabus.json", syl.as_str()),
            ("content/questions/t.json", file.as_str()),
        ]);
        let mut h = History::default();
        for id in ids.iter().filter(|id| !id.starts_with('n')) {
            let score = if id.starts_with('r') { 1.0 } else { 0.0 };
            h.questions.insert(id.clone(), vec![Attempt { score, ..Default::default() }]);
        }
        h.last_wrong.extend(ids.iter().filter(|id| id.starts_with('w')).cloned());
        h.flagged.extend(ids.iter().filter(|id| id.starts_with('f')).cloned());
        let unit = super::Scope::Unit("mat-u1".into());
        let count = |v: &[String], p: char| v.iter().filter(|id| id.starts_with(p)).count();
        for _ in 0..20 {
            // 10 domande: 7 mai viste e 3 da rivedere (prima le insicure), nessuna già giusta
            let v = super::practice(&c, &h, &unit, 10);
            assert_eq!(v.len(), 10);
            assert_eq!(count(&v, 'n'), 7, "{v:?}");
            assert_eq!(count(&v, 'f'), 3, "{v:?}");
            assert_eq!(count(&v, 'r'), 0, "{v:?}");
            // 18: finite le mai viste, tutte le da rivedere; poi 3 delle già giuste
            let v = super::practice(&c, &h, &unit, 18);
            assert_eq!((count(&v, 'n'), count(&v, 'w') + count(&v, 'f'), count(&v, 'r')), (7, 8, 3), "{v:?}");
        }
        // poche da rivedere: le mai viste completano
        let mut few = h.clone();
        few.last_wrong.clear();
        few.flagged.retain(|id| id == "f0");
        let v = super::practice(&c, &few, &unit, 10);
        assert_eq!(count(&v, 'n'), 7, "{v:?}");
        assert!(v.contains(&"f0".to_string()), "{v:?}");
        // e il resto dalle già fatte più deboli (punteggio 0), non dalle giuste
        assert_eq!((v.len(), count(&v, 'r')), (10, 0), "{v:?}");

        // ripasso: le lacune («Non lo sapevo», «Non lo so») prima delle insicure e delle sbagliate
        let mut gaps = h.clone();
        gaps.questions.get_mut("w3").unwrap()[0].why = Some("lacuna".into());
        gaps.questions.get_mut("w4").unwrap()[0].dontknow = true;
        gaps.questions.get_mut("w0").unwrap()[0].why = Some("distrazione".into());
        for _ in 0..20 {
            let mut v = super::review(&c, &gaps, &unit, 2);
            v.sort();
            assert_eq!(v, ["w3", "w4"]);
            // senza tipo di errore: prima le insicure, come prima
            assert_eq!(count(&super::review(&c, &h, &unit, 3), 'f'), 3);
        }
    }

    #[test]
    fn first_pass_prefers_exam_like_sources_until_the_topic_reaches_30_percent() {
        use crate::progress::{Attempt, History};
        let mut syl: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../examples/esempio/content/syllabus.json"
            ))
            .unwrap(),
        )
        .unwrap();
        syl["exam"]["source_priority"] = serde_json::json!([{"tag":"tb","w":0.8},{"tag":"ed","w":0.4}]);
        let syl = syl.to_string();
        // argomento con 10 domande tb, 10 ed e 6 già fatte (per alzare la padronanza)
        let mut ids: Vec<String> = Vec::new();
        for (p, k) in [("tb01", 10), ("ed05", 10), ("x", 6)] {
            ids.extend((0..k).map(|i| format!("mat-{p}-{i:03}")));
        }
        let qs: Vec<String> = ids
            .iter()
            .map(|id| {
                format!(r#"{{"id":"{id}","topic":"mat-u1-t1","type":"mcq","text":"?","options":["x","y"],"answer":0}}"#)
            })
            .collect();
        let file = format!(r#"{{"schema":1,"questions":[{}]}}"#, qs.join(","));
        let c = crate::content::Content::from_files([
            ("content/syllabus.json", syl.as_str()),
            ("content/questions/t.json", file.as_str()),
        ]);
        let topic = super::Scope::Topic("mat-u1-t1".into());
        let tb = |v: &[String]| v.iter().filter(|id| id.starts_with("mat-tb")).count();
        // padronanza 0: almeno 8 tb su 10
        let h = History::default();
        for _ in 0..200 {
            let v = super::practice(&c, &h, &topic, 10);
            assert_eq!(v.len(), 10);
            assert!(tb(&v) >= 8, "{v:?}");
            // anche il ripasso distanziato pesca le mai viste allo stesso modo
            let v = super::spaced(&c, &h, "mat-u1-t1", 10);
            assert!(tb(&v) >= 8, "{v:?}");
        }
        // padronanza 50% (6 già fatte a metà): scelta mista come prima
        let mut half = History::default();
        for id in ids.iter().filter(|id| id.starts_with("mat-x")) {
            half.questions.insert(id.clone(), vec![Attempt { score: 0.5, ..Default::default() }]);
        }
        assert!((crate::progress::auto_mastery(&c, &half)["mat-u1-t1"] - 0.5).abs() < 1e-9);
        let runs = 300;
        let total: usize = (0..runs).map(|_| tb(&super::practice(&c, &half, &topic, 10))).sum();
        let mean = total as f64 / runs as f64;
        assert!((4.0..6.0).contains(&mean), "media tb {mean}");
        // senza source_priority: casuale anche a padronanza 0
        let plain = crate::content::Content::from_files([
            ("content/syllabus.json", include_str!("../../../examples/esempio/content/syllabus.json")),
            ("content/questions/t.json", file.as_str()),
        ]);
        let total: usize = (0..runs).map(|_| tb(&super::practice(&plain, &h, &topic, 10))).sum();
        // 10 tb su 26 mai viste: in media 10 × 10/26 ≈ 3,85
        let mean = total as f64 / runs as f64;
        assert!((3.2..4.5).contains(&mean), "media tb {mean}");
    }

    #[test]
    fn source_weight_matches_id_segment_then_group() {
        use crate::model::{ExamRules, Question, SourcePriority, SOURCE_WEIGHT_DEFAULT};
        let rules = ExamRules {
            source_priority: vec![
                SourcePriority { tag: "e26a1".into(), w: 1.0 },
                SourcePriority { tag: "adhoc".into(), w: 0.9 },
                SourcePriority { tag: "ed".into(), w: 0.4 },
            ],
            ..Default::default()
        };
        let q = |id: &str, group: &str| -> Question {
            serde_json::from_value(serde_json::json!({"id":id,"topic":"t","type":"mcq","text":"?","options":["a","b"],"answer":0,"group":group}))
                .unwrap()
        };
        assert_eq!(rules.source_weight(&q("bio-ed13-c001", "")), 0.4);
        assert_eq!(rules.source_weight(&q("chi-e26a1-01", "Prova ufficiale")), 1.0);
        assert_eq!(rules.source_weight(&q("chi-u1-x001", "Claude · Banca ad hoc 2026")), 0.9);
        // «ed» è troppo corto per cercarlo nel gruppo
        assert_eq!(rules.source_weight(&q("bio-u1-q001", "Domande di base · Medicina")), SOURCE_WEIGHT_DEFAULT);
    }

    #[test]
    fn exam_from_uses_only_allowed_sources_and_fills_from_others_when_asked() {
        use super::{exam_from, ExamRules, SimPick};
        let syl = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/esempio/content/syllabus.json"
        ))
        .unwrap();
        let mut qs = Vec::new();
        for i in 0..6 {
            let src = if i < 2 { "Rossi" } else { "Bianchi" };
            qs.push(format!(
                r#"{{"id":"q{i}","topic":"mat-u1-t1","type":"mcq","text":"?","options":["x","y"],"answer":0,"source":"{src}"}}"#
            ));
        }
        let file = format!(r#"{{"schema":1,"questions":[{}]}}"#, qs.join(","));
        let c = crate::content::Content::from_files([
            ("content/syllabus.json", syl.as_str()),
            ("content/questions/t.json", file.as_str()),
        ]);
        let sid = c.syllabus().subjects[0].id.clone();
        let rules = ExamRules { mcq: 4, fill: 0, ..c.syllabus().exam.clone() };
        let rossi = |q: &crate::model::Question| q.source_group() == "Rossi";
        let seen = |id: &str| id == "q0";
        let only = SimPick { allowed: &rossi, seen: &seen, prefer_unseen: true, fill_others: false, weights: None };
        let v = exam_from(&c, &sid, &rules, &only);
        assert_eq!(v.len(), 2, "solo le 2 di Rossi: prova più corta");
        assert!(v.iter().all(|id| id == "q0" || id == "q1"));
        let fill = SimPick { allowed: &rossi, seen: &seen, prefer_unseen: true, fill_others: true, weights: None };
        let v = exam_from(&c, &sid, &rules, &fill);
        assert_eq!(v.len(), 4);
        assert!(!v.contains(&"q0".to_string()), "la già vista lascia il posto a una mai vista di un'altra fonte");
    }

    #[test]
    fn exam_follows_unit_weights_and_zero_excludes_the_unit() {
        use super::{exam_from, ExamRules, SimPick};
        use crate::simweights::{Mode, Weights};
        use std::collections::BTreeMap;
        let syl = r#"{"schema":1,"title":"T","exam":{"questions":10,"mcq":6,"fill":4,"options":2,"minutes":10,
            "correct":1,"wrong":0,"omitted":0,"pass":1},"subjects":[{"id":"chi","name":"Chimica","units":[
            {"id":"chi-u1","n":1,"name":"A","cfu":1,"exam_weight":{"fill":3},"topics":[{"id":"chi-u1-t1","name":"T"}]},
            {"id":"chi-u2","n":2,"name":"B","cfu":1,"topics":[{"id":"chi-u2-t1","name":"T"}]}]}]}"#;
        let mut qs = Vec::new();
        for u in 1..=2 {
            for i in 0..10 {
                qs.push(format!(
                    r#"{{"id":"chi-u{u}-q{i:03}","topic":"chi-u{u}-t1","type":"mcq","text":"?","options":["x","y"],"answer":0}}"#
                ));
                qs.push(format!(
                    r#"{{"id":"chi-u{u}-f{i:03}","topic":"chi-u{u}-t1","type":"fill","text":"?","answers":["x"],"explanation":"e"}}"#
                ));
            }
        }
        let file = format!(r#"{{"schema":1,"questions":[{}]}}"#, qs.join(","));
        let c =
            crate::content::Content::from_files([("content/syllabus.json", syl), ("content/questions/t.json", &file)]);
        let rules: ExamRules = c.syllabus().exam.clone();
        let all = |_: &crate::model::Question| true;
        let never = |_: &str| false;
        // (crocette, completamenti) dell'unità 1
        let unit1 = |v: &[String]| {
            let n = |k: &str| v.iter().filter(|id| id.starts_with(&format!("chi-u1-{k}"))).count();
            (n("q"), n("f"))
        };
        // dal pacchetto: crocette 1:1 (cfu), completamenti 3:1 (exam_weight)
        let p = SimPick { allowed: &all, seen: &never, prefer_unseen: false, fill_others: true, weights: None };
        let v = exam_from(&c, "chi", &rules, &p);
        assert_eq!((v.len(), unit1(&v)), (10, (3, 3)));
        let w = |u: [f64; 2], f: [f64; 2]| Weights {
            mode: Mode::Mano,
            units: BTreeMap::from([("chi-u1".to_string(), u[0]), ("chi-u2".to_string(), u[1])]),
            fill: if f == u {
                BTreeMap::new()
            } else {
                BTreeMap::from([("chi-u1".to_string(), f[0]), ("chi-u2".to_string(), f[1])])
            },
        };
        let x = w([2.0, 1.0], [2.0, 1.0]);
        let p = SimPick { allowed: &all, seen: &never, prefer_unseen: false, fill_others: true, weights: Some(&x) };
        let v = exam_from(&c, "chi", &rules, &p);
        assert_eq!((v.len(), unit1(&v)), (10, (4, 3)), "stessi pesi per i due tipi");
        let x = w([2.0, 1.0], [1.0, 3.0]);
        let p = SimPick { allowed: &all, seen: &never, prefer_unseen: false, fill_others: true, weights: Some(&x) };
        let v = exam_from(&c, "chi", &rules, &p);
        assert_eq!((v.len(), unit1(&v)), (10, (4, 1)), "completamenti con i loro pesi");
        let x = w([0.0, 1.0], [0.0, 1.0]);
        let p = SimPick { allowed: &all, seen: &never, prefer_unseen: false, fill_others: true, weights: Some(&x) };
        let v = exam_from(&c, "chi", &rules, &p);
        assert_eq!((v.len(), unit1(&v)), (10, (0, 0)), "peso 0: nessuna domanda dell'unità");
    }

    use super::apportion;

    #[test]
    fn apportion_cfu() {
        // Fisica: 0.2 1.4 1.2 0.4 1.0 1.2 0.6 su 21 domande
        let q = apportion(&[0.2, 1.4, 1.2, 0.4, 1.0, 1.2, 0.6], 21);
        assert_eq!(q.iter().sum::<usize>(), 21);
        assert_eq!(q[1], 5);
    }
}
