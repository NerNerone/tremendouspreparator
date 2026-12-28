//! Fonti delle simulazioni: quali gruppi di domande (Testbusters, EdiSES, prove ufficiali…)
//! entrano in «Nuova simulazione», prima le mai viste, e cosa fare se non bastano. La scelta è
//! salvata nelle impostazioni; il foglio lavora su una bozza («Annulla» la scarta).

use super::*;

/// Bozza del foglio «Fonti della simulazione».
#[derive(Clone, Default)]
pub(super) struct SimSrcDraft {
    pub off: Vec<String>,
    pub unseen: bool,
    pub fill: bool,
}

/// Preset del foglio.
const P_ALL: i32 = 0;
const P_BOOKS: i32 = 1;
const P_OFFICIAL: i32 = 2;

impl Ctrl {
    /// Gruppi di fonti dell'esame, in ordine di grandezza, con «prova ufficiale» e «scritte
    /// dall'AI» (per i preset).
    fn sim_groups(&self) -> Vec<(String, bool, bool)> {
        let mut n: BTreeMap<String, (usize, bool)> = BTreeMap::new();
        for q in &self.content.questions {
            let e = n.entry(q.source_group()).or_default();
            e.0 += 1;
            e.1 |= prep_core::model::source_group(&q.source) == "Prove d'esame";
        }
        let mut v: Vec<(String, usize, bool)> = n.into_iter().map(|(g, (c, o))| (g, c, o)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.into_iter()
            .map(|(g, _, official)| {
                let ai = g.to_lowercase().starts_with("claude") || g.to_lowercase().contains(" ai");
                (g, official, ai)
            })
            .collect()
    }

    /// Fonti spente in vigore: quelle scelte, o quelle del preset «Eserciziari».
    pub(super) fn sim_off_now(&self) -> Vec<String> {
        match self.store.settings().sim_off_sources {
            Some(v) => v,
            // di base «Eserciziari»: prove ufficiali da parte e niente domande scritte dall'AI
            None => self.sim_groups().into_iter().filter(|g| g.1 || g.2).map(|g| g.0).collect(),
        }
    }

    /// Le domande di una simulazione con le fonti e il peso delle unità scelti (e i pesi usati).
    pub(super) fn sim_pick(&self, subject: &str) -> (Vec<String>, Option<prep_core::simweights::Weights>) {
        let set = self.store.settings();
        let off = self.sim_off_now();
        let rules = self.sim_rules();
        let allowed = |q: &Question| !off.contains(&q.source_group());
        let seen = |id: &str| self.history.questions.contains_key(id);
        let weights = self
            .content
            .subject(subject)
            .map(|s| prep_core::simweights::resolve(s, &set.sim_weights.get(subject).cloned().unwrap_or_default()));
        let pick = select::SimPick {
            allowed: &allowed,
            seen: &seen,
            prefer_unseen: set.sim_unseen_first,
            fill_others: set.sim_fill_others,
            weights: weights.as_ref(),
        };
        (select::exam_from(&self.content, subject, &rules, &pick), weights)
    }

    /// Materie della simulazione: tutte se `sid` è vuoto, altrimenti quelle elencate («bio,fis»).
    pub(super) fn sim_subjects(&self, sid: &str) -> Vec<String> {
        if sid.is_empty() {
            self.content.syllabus().subjects.iter().map(|s| s.id.clone()).collect()
        } else {
            sid.split(',').map(String::from).collect()
        }
    }

    pub(super) fn sim_src_show(&mut self, sid: &str) {
        let set = self.store.settings();
        self.sim_src_sid = sid.to_string();
        self.sim_src_draft =
            Some(SimSrcDraft { off: self.sim_off_now(), unseen: set.sim_unseen_first, fill: set.sim_fill_others });
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sim_src_open(true);
        st.set_sheet_open(true);
        self.refresh_sim_src();
    }

    pub(super) fn sim_src_close(&mut self, apply: bool) {
        if let Some(d) = self.sim_src_draft.take().filter(|_| apply) {
            let mut s = self.store.settings();
            s.sim_off_sources = Some(d.off);
            s.sim_unseen_first = d.unseen;
            s.sim_fill_others = d.fill;
            let _ = self.store.save_settings(&s);
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sim_src_open(false);
        st.set_sheet_open(false);
        self.refresh_sim_src();
    }

    pub(super) fn sim_src_toggle(&mut self, g: &str) {
        if let Some(d) = self.sim_src_draft.as_mut() {
            match d.off.iter().position(|x| x == g) {
                Some(i) => {
                    d.off.remove(i);
                }
                None => d.off.push(g.to_string()),
            }
        }
        self.refresh_sim_src();
    }

    pub(super) fn sim_src_preset(&mut self, p: i32) {
        let groups = self.sim_groups();
        if let Some(d) = self.sim_src_draft.as_mut() {
            d.off =
                groups.iter().filter(|(_, official, ai)| preset_off(p, *official, *ai)).map(|g| g.0.clone()).collect();
        }
        self.refresh_sim_src();
    }

    pub(super) fn sim_src_flags(&mut self, unseen: Option<bool>, fill: Option<bool>) {
        if let Some(d) = self.sim_src_draft.as_mut() {
            if let Some(u) = unseen {
                d.unseen = u;
            }
            if let Some(f) = fill {
                d.fill = f;
            }
        }
        self.refresh_sim_src();
    }

    /// Riga «Fonti» della card e, se aperto, il foglio.
    pub(super) fn refresh_sim_src(&mut self) {
        let groups = self.sim_groups();
        let draft = self.sim_src_draft.clone();
        let off = draft.as_ref().map(|d| d.off.clone()).unwrap_or_else(|| self.sim_off_now());
        let on: Vec<&String> = groups.iter().map(|g| &g.0).filter(|g| !off.contains(g)).collect();
        let label = match on.len() {
            n if n == groups.len() => "Tutte".to_string(),
            0 => "Nessuna".to_string(),
            n => format!("{n} di {}", groups.len()),
        };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sim_src_label(ss(label));
        let Some(d) = draft else { return };
        // conteggi per le materie scelte: risposta multipla, completamento, già viste
        let subjects = self.sim_subjects(&self.sim_src_sid);
        let in_scope = |q: &Question| {
            self.content.unit_of_topic(&q.topic).is_some_and(|u| {
                subjects.iter().any(|s| self.content.subject(s).is_some_and(|x| x.units.iter().any(|y| y.id == u.id)))
            })
        };
        let mut count: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
        for q in self.content.questions.iter().filter(|q| in_scope(q)) {
            let e = count.entry(q.source_group()).or_default();
            match q.kind {
                QKind::Mcq => e.0 += 1,
                QKind::Fill => e.1 += 1,
            }
            if self.history.questions.contains_key(&q.id) {
                e.2 += 1;
            }
        }
        let rows: Vec<SimSrcVM> = groups
            .iter()
            .filter(|g| count.contains_key(&g.0))
            .map(|(g, official, ai)| {
                let (m, f, seen) = count[g];
                let tot = (m + f).max(1);
                let parts = format!("{} a risposta multipla · {} completamenti", it_num(m), it_num(f));
                let sub = if *official {
                    format!("{parts} · prova d'esame")
                } else if *ai {
                    format!("{parts} · scritte dall'AI")
                } else if seen > 0 {
                    format!("{parts} · {}% già viste", (seen * 100).div_ceil(tot))
                } else {
                    parts
                };
                SimSrcVM {
                    id: ss(g),
                    name: ss(g),
                    sub: ss(sub),
                    seen: seen as f32 / tot as f32,
                    on: !d.off.contains(g),
                    aside: *official && d.off.contains(g),
                }
            })
            .collect();
        // preset in vigore
        let is = |p: i32| groups.iter().all(|(g, official, ai)| preset_off(p, *official, *ai) == d.off.contains(g));
        let preset = [P_ALL, P_BOOKS, P_OFFICIAL].into_iter().find(|p| is(*p)).unwrap_or(-1);
        // bastano?
        let rules = self.sim_rules();
        let mut short: Vec<String> = Vec::new();
        let mut stale: Vec<String> = Vec::new();
        for s in &subjects {
            let Some(sub) = self.content.subject(s) else { continue };
            let name = if sub.short.is_empty() { sub.name.clone() } else { sub.short.clone() };
            for (kind, need, what) in
                [(QKind::Mcq, rules.mcq, "a risposta multipla"), (QKind::Fill, rules.fill, "completamenti")]
            {
                if need == 0 {
                    continue;
                }
                let pool: Vec<&Question> = sub
                    .units
                    .iter()
                    .flat_map(|u| self.content.questions_in_unit(u))
                    .filter(|q| q.kind == kind && !d.off.contains(&q.source_group()))
                    .collect();
                let fresh = pool.iter().filter(|q| !self.history.questions.contains_key(&q.id)).count();
                if pool.len() < need {
                    short.push(format!("{name}: {} di {need} {what}", pool.len()));
                } else if d.unseen && fresh < need {
                    stale.push(format!("{name}: mai viste {fresh} di {need} {what}"));
                }
            }
        }
        let scope = if subjects.len() == 1 {
            format!(
                "{} · {} domande",
                self.content.subject(&subjects[0]).map(|s| s.name.clone()).unwrap_or_default(),
                rules.questions
            )
        } else {
            format!("{} domande a materia", rules.questions)
        };
        let (ok, warn, ra, rb) = if !short.is_empty() {
            (
                String::new(),
                format!("Non bastano. {}.", short.join("; ")),
                "Completa con le altre fonti",
                "Fai una prova più corta (punteggio in proporzione)",
            )
        } else if !stale.is_empty() {
            (
                String::new(),
                format!("Bastano, ma molte già viste. {}.", stale.join("; ")),
                "Completa con domande mai viste di altre fonti",
                "Va bene così (anche già viste)",
            )
        } else {
            let per = if subjects.len() == 1 { "" } else { " per ogni materia" };
            (
                format!("Bastano: {} a risposta multipla + {} completamenti{per}.", rules.mcq, rules.fill),
                String::new(),
                "",
                "",
            )
        };
        st.set_sim_src_scope(ss(scope));
        st.set_sim_src_rows(model(rows));
        st.set_sim_src_preset(preset);
        st.set_sim_src_unseen(d.unseen);
        st.set_sim_src_fill(d.fill);
        st.set_sim_src_ok(ss(ok));
        st.set_sim_src_warn(ss(warn));
        st.set_sim_src_ra(ss(ra));
        st.set_sim_src_rb(ss(rb));
    }

    /// «Testbusters 14 · EdiSES 17»: da dove venivano le domande di una simulazione.
    pub(super) fn sim_sources_of(&self, s: &Session) -> String {
        let mut n: BTreeMap<String, usize> = BTreeMap::new();
        for it in &s.items {
            if let Some(q) = self.content.question(&it.id) {
                *n.entry(q.source_group()).or_default() += 1;
            }
        }
        let mut v: Vec<(String, usize)> = n.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.into_iter().map(|(g, c)| format!("{g} {c}")).collect::<Vec<_>>().join(" · ")
    }
}

/// Il preset `p` spegne il gruppo (prova ufficiale, scritto dall'AI)?
fn preset_off(p: i32, official: bool, ai: bool) -> bool {
    match p {
        P_ALL => false,
        P_BOOKS => official || ai,
        _ => !official,
    }
}

// ---------- fonti dei quiz del piano, delle unità e degli argomenti ----------
// Una sola scelta (`qz.off_sources`, salvata) per il «Quiz sull'argomento» del piano, i quiz di
// unità e di argomento e il quiz personalizzato. Dal foglio dell'argomento del piano si apre il
// foglio «Fonti delle domande»: vale subito, niente bozza.

impl Ctrl {
    /// Le fonti sono cambiate (chip, foglio o preset): salva e aggiorna chi le mostra.
    pub(super) fn qz_sources_changed(&mut self) {
        let mut s = self.store.settings();
        s.quiz_off_sources = self.qz.off_sources.iter().cloned().collect();
        let _ = self.store.save_settings(&s);
        if !self.unit_id.is_empty() {
            self.refresh_unit();
        }
        self.refresh_gp_src();
    }

    pub(super) fn gp_src_show(&mut self) {
        let ui = self.ui();
        ui.global::<AppState>().set_gp_src_open(true);
        self.refresh_gp_src();
    }

    /// Mappa a tappe, freccia di «Corri»: le stesse fonti, poi si parte dal foglio.
    pub(super) fn map_sources(&mut self, topic: &str) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_gp_topic(ss(topic));
        st.set_gp_src_map(true);
        st.set_sheet_open(true);
        self.gp_src_show();
    }

    pub(super) fn gp_src_close(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_gp_src_open(false);
        if st.get_gp_src_map() {
            st.set_gp_src_map(false);
            st.set_sheet_open(false);
        }
    }

    pub(super) fn gp_src_preset(&mut self, p: i32) {
        self.qz.off_sources =
            self.sim_groups().into_iter().filter(|(_, o, a)| preset_off(p, *o, *a)).map(|g| g.0).collect();
        self.refresh_quiz_setup();
        self.qz_sources_changed();
    }

    pub(super) fn gp_src_set_n(&mut self, n: i32) {
        if n <= 0 {
            return;
        }
        let n = n.clamp(1, 200) as u32;
        let mut s = self.store.settings();
        s.quiz_practice_n = n;
        let _ = self.store.save_settings(&s);
        self.qz.n = n as usize;
        self.refresh_quiz_setup();
        self.refresh_gp_src();
    }

    /// Link «Eserciziari · 38» del foglio dell'argomento e, se aperto, il foglio delle fonti.
    pub(super) fn refresh_gp_src(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let topic = st.get_gp_topic().to_string();
        let groups = self.sim_groups();
        let off = &self.qz.off_sources;
        // domande sull'argomento per fonte: tutte e mai viste
        let mut count: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for q in self.content.questions.iter().filter(|q| q.topic == topic) {
            let e = count.entry(q.source_group()).or_default();
            e.0 += 1;
            if !self.history.questions.contains_key(&q.id) {
                e.1 += 1;
            }
        }
        let (mut avail, mut fresh) = (0, 0);
        for (g, (n, u)) in &count {
            if !off.contains(g) {
                avail += n;
                fresh += u;
            }
        }
        let preset = [P_ALL, P_BOOKS, P_OFFICIAL]
            .into_iter()
            .find(|p| groups.iter().all(|(g, o, a)| preset_off(*p, *o, *a) == off.contains(g)))
            .unwrap_or(-1);
        let name = match preset {
            P_ALL => "Tutte".to_string(),
            P_BOOKS => "Eserciziari".to_string(),
            P_OFFICIAL => "Ufficiali".to_string(),
            _ => {
                let on = count.keys().filter(|g| !off.contains(*g)).count();
                format!("{on} di {} fonti", count.len())
            }
        };
        let rows: Vec<SimSrcVM> = groups
            .iter()
            .filter(|g| count.contains_key(&g.0))
            .map(|(g, _, _)| {
                let (n, u) = count[g];
                SimSrcVM {
                    id: ss(g),
                    name: ss(g),
                    sub: ss(format!("{n} sull'argomento · {u} mai viste")),
                    seen: (n - u) as f32 / n.max(1) as f32,
                    on: !off.contains(g),
                    aside: false,
                }
            })
            .collect();
        let foot = if avail == 0 {
            "Nessuna domanda sull'argomento dalle fonti accese: il quiz userà tutte le fonti.".to_string()
        } else {
            format!(
                "{avail} {} sull'argomento, {fresh} mai {}",
                if avail == 1 { "domanda" } else { "domande" },
                if fresh == 1 { "vista" } else { "viste" }
            )
        };
        st.set_gp_src_link(rows.len() > 1);
        st.set_gp_src_label(ss(format!("{name} · {avail}")));
        st.set_gp_src_rows(model(rows));
        st.set_gp_src_preset(preset);
        st.set_gp_src_n(self.practice_n() as i32);
        st.set_gp_src_foot(ss(foot));
        st.set_gp_src_empty(avail == 0);
    }
}

/// 4959 → «4.959».
pub(super) fn it_num(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}
