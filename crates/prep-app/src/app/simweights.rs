//! Peso delle unità nelle simulazioni: riga della card «Nuova simulazione» e foglio per materia
//! (dal pacchetto, a caso, a mano). Il foglio lavora su bozze per materia; «Salva» le scrive nelle
//! impostazioni, «Annulla» le scarta. La logica è in `prep_core::simweights`.

use super::*;
use prep_core::model::QKind;
use prep_core::simweights::{self as sw, Mode, Weights};

/// Pesi in vigore per una materia (salvati o di base).
fn current(set: &prep_core::store::Settings, sub: &prep_core::model::Subject) -> Weights {
    sw::current(sub, set.sim_weights.get(&sub.id))
}

/// «3 · 2 · 2 · 1»
fn list(sub: &prep_core::model::Subject, w: &BTreeMap<String, f64>) -> String {
    sub.units.iter().map(|u| num(w.get(&u.id).copied().unwrap_or(0.0))).collect::<Vec<_>>().join(" · ")
}

fn num(x: f64) -> String {
    if x.fract() == 0.0 {
        format!("{x:.0}")
    } else {
        format!("{x:.1}").replace('.', ",")
    }
}

fn mode_word(m: Mode) -> &'static str {
    match m {
        Mode::Pacchetto => "dal pacchetto",
        Mode::Caso => "a caso",
        Mode::Mano => "a mano",
    }
}

impl Ctrl {
    /// Riga della card per «Tutte» e per ogni materia e, se aperto, il foglio.
    pub(super) fn refresh_sim_w(&mut self) {
        let set = self.store.settings();
        let subs = self.content.syllabus().subjects.clone();
        let mut labels = vec![];
        let mut subs_txt = vec![];
        // «Tutte»: una parola per materia
        let all: Vec<Mode> = subs.iter().map(|s| current(&set, s).mode).collect();
        if all.iter().all(|m| *m == all[0]) && !all.is_empty() {
            labels.push(ss(format!("Peso delle unità: {}", mode_word(all[0]))));
            subs_txt.push(ss("in tutte le materie · si cambia per materia"));
        } else {
            labels.push(ss("Peso delle unità: per materia"));
            subs_txt.push(ss(subs
                .iter()
                .zip(&all)
                .map(|(s, m)| format!("{} {}", if s.short.is_empty() { &s.name } else { &s.short }, mode_word(*m)))
                .collect::<Vec<_>>()
                .join(" · ")));
        }
        for s in &subs {
            let w = current(&set, s);
            labels.push(ss(format!("Peso delle unità: {}", mode_word(w.mode))));
            subs_txt.push(ss(match w.mode {
                Mode::Pacchetto => format!("{} unità · più domande dove ci sono più CFU", s.units.len()),
                Mode::Caso => {
                    format!("un peso da {} a {} per unità, nuovo a ogni prova", sw::RANDOM_MIN, sw::RANDOM_MAX)
                }
                Mode::Mano if w.split() => format!(
                    "crocette {} · completamenti {}",
                    list(s, &sw::manual(s, &w.units, QKind::Mcq)),
                    list(s, &sw::manual(s, &w.fill, QKind::Fill))
                ),
                Mode::Mano => list(s, &sw::manual(s, &w.units, QKind::Mcq)),
            }));
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sw_labels(model(labels));
        st.set_sw_subs(model(subs_txt));
        let Some((sid, drafts)) = self.sim_w.clone() else { return };
        let Some(sub) = self.content.subject(&sid).cloned() else { return };
        let rules = self.content.syllabus().exam.clone();
        let w = drafts.get(&sid).cloned().unwrap_or_else(|| current(&set, &sub));
        let pkg = sw::package_has(&sub);
        // pesi che si vedono: a caso, in media tutti uguali
        let shown: Weights = match w.mode {
            Mode::Pacchetto => sw::resolve(&sub, &Weights::default()),
            Mode::Caso => Weights {
                mode: Mode::Caso,
                units: sub.units.iter().map(|u| (u.id.clone(), 1.0)).collect(),
                fill: BTreeMap::new(),
            },
            Mode::Mano => sw::resolve(&sub, &w),
        };
        // schede «Crocette» / «Completamenti» quando i due tipi hanno pesi diversi
        let tabs = shown.split() && w.mode != Mode::Caso;
        let kind = if tabs && self.sim_w_kind == 1 { QKind::Fill } else { QKind::Mcq };
        let ws = shown.for_kind(kind);
        let counts = sw::preview(&sub, &shown, &rules);
        // a caso: in media ogni unità ha la stessa parte della prova
        let per_unit_avg = num(((rules.mcq + rules.fill) as f64 / sub.units.len().max(1) as f64 * 10.0).round() / 10.0);
        let max = ws.values().copied().fold(0.0_f64, f64::max).max(1.0);
        let rows: Vec<SwRowVM> = sub
            .units
            .iter()
            .zip(counts)
            .map(|(u, (a, b))| {
                let x = ws.get(&u.id).copied().unwrap_or(0.0);
                let n = match (tabs, kind) {
                    (false, _) => a + b,
                    (true, QKind::Mcq) => a,
                    (true, QKind::Fill) => b,
                };
                SwRowVM {
                    id: ss(&u.id),
                    name: ss(format!("{} · {}", u.n, u.name)),
                    weight: ss(if w.mode == Mode::Caso {
                        format!("{}–{}", sw::RANDOM_MIN, sw::RANDOM_MAX)
                    } else {
                        num(x)
                    }),
                    share: if w.mode == Mode::Caso { 0.0 } else { (x / max) as f32 },
                    count: ss(match (w.mode, n) {
                        (Mode::Caso, _) if !sub.units.is_empty() => format!("in media ≈ {per_unit_avg}"),
                        (_, 0) => "nessuna domanda".to_string(),
                        _ if !tabs => format!("≈ {a} + {b}"),
                        (_, 1) => "≈ 1 domanda".to_string(),
                        (_, n) => format!("≈ {n} domande"),
                    }),
                }
            })
            .collect();
        let pkg_list = |k: QKind| list(&sub, &sw::package(&sub, k));
        let pkg_txt = if sw::package_split(&sub) {
            format!("crocette {} e completamenti {}", pkg_list(QKind::Mcq), pkg_list(QKind::Fill))
        } else {
            pkg_list(QKind::Mcq)
        };
        let legend = if tabs { "" } else { " «≈ 7 + 4»: crocette + completamenti." };
        let hint = match w.mode {
            Mode::Pacchetto => format!("Il pacchetto dà {pkg_txt}: più domande dove il peso è più alto.{legend}"),
            Mode::Caso if pkg => format!(
                "A ogni simulazione l'app estrae un peso da {} a {} per unità, a parte per crocette e completamenti, così ogni prova ha una forma diversa. I pesi usati restano nel registro.",
                sw::RANDOM_MIN,
                sw::RANDOM_MAX
            ),
            Mode::Caso => format!(
                "Il pacchetto non indica quanto pesa ogni unità: a ogni simulazione l'app estrae un peso da {} a {} per unità, a parte per crocette e completamenti, così ogni prova ha una forma diversa. I pesi usati restano nel registro.",
                sw::RANDOM_MIN,
                sw::RANDOM_MAX
            ),
            Mode::Mano if pkg => {
                format!("Il pacchetto dà {pkg_txt}. Con − e + scegli tu; peso 0 esclude l'unità.{legend}")
            }
            Mode::Mano => format!("Si parte da 1 per tutte: con − e + scegli tu; peso 0 esclude l'unità.{legend}"),
        };
        let all_subs: Vec<SwSubVM> = subs
            .iter()
            .map(|s| SwSubVM {
                id: ss(&s.id),
                name: ss(if s.short.is_empty() { &s.name } else { &s.short }),
                on: s.id == sid,
            })
            .collect();
        st.set_sw_title_sub(ss(format!(
            "{} · {} a risposta multipla + {} da completare",
            sub.name, rules.mcq, rules.fill
        )));
        st.set_sw_subjects(model(all_subs));
        st.set_sw_mode(match w.mode {
            Mode::Pacchetto => 0,
            Mode::Caso => 1,
            Mode::Mano => 2,
        });
        st.set_sw_pkg(pkg);
        st.set_sw_same(!w.split());
        st.set_sw_tabs(tabs);
        st.set_sw_kind(if kind == QKind::Fill { 1 } else { 0 });
        st.set_sw_kind_labels(model(vec![
            ss(format!("Crocette · {}", rules.mcq)),
            ss(format!("Completamenti · {}", rules.fill)),
        ]));
        st.set_sw_hint(ss(hint));
        st.set_sw_rows(model(rows));
    }

    /// Apre il foglio sulla materia `sid` (vuota: la prima).
    pub(super) fn sim_w_show(&mut self, sid: &str) {
        let subs = &self.content.syllabus().subjects;
        let Some(first) = subs.iter().find(|s| s.id == sid).or(subs.first()) else { return };
        let set = self.store.settings();
        let drafts: BTreeMap<String, Weights> = subs.iter().map(|s| (s.id.clone(), current(&set, s))).collect();
        self.sim_w = Some((first.id.clone(), drafts));
        self.sim_w_kind = 0;
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sw_open(true);
        st.set_sheet_open(true);
        self.refresh_sim_w();
    }

    pub(super) fn sim_w_subject(&mut self, sid: &str) {
        if let Some((cur, _)) = self.sim_w.as_mut() {
            *cur = sid.to_string();
        }
        self.refresh_sim_w();
    }

    /// Bozza della materia nel foglio.
    fn sim_w_draft(&mut self) -> Option<(prep_core::model::Subject, &mut Weights)> {
        let (sid, drafts) = self.sim_w.as_mut()?;
        let sub = self.content.subject(sid)?.clone();
        Some((sub, drafts.get_mut(sid)?))
    }

    pub(super) fn sim_w_mode(&mut self, m: i32) {
        if let Some((sub, w)) = self.sim_w_draft() {
            let mode = match m {
                0 if sw::package_has(&sub) => Mode::Pacchetto,
                0 => return,
                1 => Mode::Caso,
                _ => Mode::Mano,
            };
            if mode == Mode::Mano && w.mode != Mode::Mano {
                // a mano si parte da quello che si vedeva: i pesi del pacchetto (o 1), oppure
                // quelli scelti prima in questo foglio
                if w.units.is_empty() {
                    *w = sw::manual_start(&sub);
                } else {
                    w.fill = if w.split() { sw::manual(&sub, &w.fill, QKind::Fill) } else { BTreeMap::new() };
                    w.units = sw::manual(&sub, &w.units, QKind::Mcq);
                }
            }
            w.mode = mode;
        }
        self.refresh_sim_w();
    }

    /// − e + su un'unità (si passa ad «A mano»), per il tipo di domanda della scheda aperta.
    pub(super) fn sim_w_step(&mut self, unit: &str, delta: i32) {
        let fill = self.sim_w_kind == 1;
        if let Some((sub, w)) = self.sim_w_draft() {
            if w.mode != Mode::Mano {
                *w = sw::manual_start(&sub);
            }
            w.units = sw::manual(&sub, &w.units, QKind::Mcq);
            if w.split() {
                w.fill = sw::manual(&sub, &w.fill, QKind::Fill);
            }
            let map = if fill && w.split() { &mut w.fill } else { &mut w.units };
            let x = map.get(unit).copied().unwrap_or(1.0);
            // da un peso con la virgola si va all'intero vicino
            let next = if delta > 0 { x.floor() + 1.0 } else { x.ceil() - 1.0 };
            map.insert(unit.to_string(), next.clamp(0.0, sw::MAX_WEIGHT));
        }
        self.refresh_sim_w();
    }

    /// «Stessi pesi per crocette e completamenti»: spento, i completamenti partono dai pesi
    /// delle crocette e si apre la loro scheda; acceso, tornano uguali alle crocette.
    pub(super) fn sim_w_same(&mut self, same: bool) {
        let mut kind = 0;
        if let Some((sub, w)) = self.sim_w_draft() {
            if w.mode != Mode::Mano {
                *w = sw::manual_start(&sub);
            }
            w.units = sw::manual(&sub, &w.units, QKind::Mcq);
            if same {
                w.fill.clear();
            } else {
                if !w.split() {
                    w.fill = w.units.clone();
                }
                kind = 1;
            }
        }
        self.sim_w_kind = kind;
        self.refresh_sim_w();
    }

    /// Scheda «Crocette» (0) o «Completamenti» (1).
    pub(super) fn sim_w_kind(&mut self, k: i32) {
        self.sim_w_kind = usize::from(k == 1);
        self.refresh_sim_w();
    }

    /// «Torna al pacchetto» (o, senza pesi nel pacchetto, al caso).
    pub(super) fn sim_w_reset(&mut self) {
        if let Some((sub, w)) = self.sim_w_draft() {
            *w = sw::current(&sub, None);
        }
        self.sim_w_kind = 0;
        self.refresh_sim_w();
    }

    pub(super) fn sim_w_close(&mut self, save: bool) {
        if let Some((_, drafts)) = self.sim_w.take().filter(|_| save) {
            let mut s = self.store.settings();
            for (sid, w) in drafts {
                let Some(sub) = self.content.subject(&sid) else { continue };
                // la scelta di base non si scrive: così segue il pacchetto se cambia
                if w == sw::current(sub, None) {
                    s.sim_weights.remove(&sid);
                } else {
                    let mano = w.mode == Mode::Mano;
                    let units = if mano { w.units } else { BTreeMap::new() };
                    let fill = if mano { w.fill } else { BTreeMap::new() };
                    s.sim_weights.insert(sid, Weights { mode: w.mode, units, fill });
                }
            }
            let _ = self.store.save_settings(&s);
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sw_open(false);
        st.set_sheet_open(false);
        self.refresh_sim_w();
    }
}
