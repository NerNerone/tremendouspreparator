//! Registro delle simulazioni: tutte quelle fatte per l'esame in uso, con media, migliore,
//! andamento e il dettaglio di ciascuna da rivedere (stessa pagina dei risultati).

use super::*;

/// Barre dell'andamento: le ultime N simulazioni.
const BARS: usize = 20;

/// « su 45 min»; vuoto se la prova era senza limite.
fn of_minutes(m: u32) -> String {
    if m == 0 {
        String::new()
    } else {
        format!(" su {m} min")
    }
}

/// «18 giuste · 2 sbagliate · 11 saltate», solo le parti che ci sono.
fn outcome(sc: &prep_core::session::Score) -> String {
    [(sc.correct, "giusta", "giuste"), (sc.wrong, "sbagliata", "sbagliate"), (sc.omitted, "saltata", "saltate")]
        .iter()
        .filter(|x| x.0 > 0)
        .map(|&(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Tempo di una prova, mai vuoto.
fn time_of(secs: f64) -> String {
    if secs < 30.0 {
        "0 min".into()
    } else {
        hm(secs)
    }
}

impl Ctrl {
    /// Simulazioni dell'esame in uso, dalla più recente.
    fn exam_sessions(&self) -> Vec<&Session> {
        let mut v: Vec<&Session> = self
            .sessions
            .iter()
            .filter(|s| s.kind == SessionKind::Exam && s.unit.is_none() && s.score.is_some())
            .collect();
        v.sort_by_key(|s| std::cmp::Reverse(s.ended_at));
        v
    }

    /// Nome di una simulazione: prova ufficiale, materia o tutto l'esame.
    fn sim_title(&self, s: &Session) -> String {
        let syl = self.content.syllabus();
        let subject = s.subject.as_deref().and_then(|id| self.content.subject(id)).map(|x| x.name.clone());
        if let Some(sid) = s.subject.as_deref() {
            for t in &syl.official {
                let prefix = format!("{sid}-{}-", t.tag);
                if !s.items.is_empty() && s.items.iter().all(|i| i.id.starts_with(&prefix)) {
                    return format!("{} · {}", subject.clone().unwrap_or_default(), t.label);
                }
            }
        }
        subject.unwrap_or_else(|| {
            let v: Vec<String> = s.by_subject(&self.content, &syl.exam).into_iter().map(|x| x.subject).collect();
            if v.is_empty() || v.len() >= syl.subjects.len() {
                "Tutte le materie".into()
            } else {
                self.subject_names(&v)
            }
        })
    }

    /// Simulazione con più materie: una riga per materia, con i suoi punti, la sua soglia e il
    /// tempo usato sulle sue domande (le materie non si sommano). Vuoto con una materia sola.
    /// Nel registro (`log`) il titolo dice anche di che prova è.
    pub(super) fn subject_rows(&self, s: &Session, log: bool) -> Vec<SimRowVM> {
        let rules = self.content.syllabus().exam.clone();
        let v = s.by_subject(&self.content, &rules);
        if v.len() < 2 {
            return Vec::new();
        }
        let total = self.content.syllabus().subjects.len();
        let at = s.ended_at.with_timezone(&Local);
        v.iter()
            .map(|x| {
                let name =
                    self.content.subject(&x.subject).map(|m| m.name.clone()).unwrap_or_else(|| x.subject.clone());
                let sc = &x.score;
                SimRowVM {
                    id: ss(&s.id),
                    date: ss(at.format("%d/%m/%Y · %H:%M").to_string()),
                    title: ss(if !log {
                        name
                    } else if v.len() < total {
                        format!("{name} · prova di {} materie", v.len())
                    } else {
                        format!("{name} · prova completa")
                    }),
                    points: ss(format!("{} / {}", it1(sc.points), it1(sc.max))),
                    frac: (sc.points / sc.max.max(1.0)).clamp(0.0, 1.0) as f32,
                    has_pass: true,
                    passed: sc.passed == Some(true),
                    sources: ss(""),
                    detail: ss(format!(
                        "{} · {}{}",
                        outcome(sc),
                        time_of(x.secs as f64),
                        // le materie hanno lo stesso tempo; prima di `minutes` era quello d'esame
                        of_minutes(s.minutes.map_or(rules.minutes, |m| m / v.len().max(1) as u32))
                    )),
                }
            })
            .collect()
    }

    pub(super) fn open_simlog(&mut self) {
        self.refresh_simlog();
        self.set_page(P_SIMLOG);
    }

    /// Riepilogo (anche per le schede Studio e Quiz) e righe del registro.
    pub(super) fn refresh_simlog(&mut self) {
        let list = self.exam_sessions();
        let n = list.len();
        let rules = self.content.syllabus().exam.clone();
        // una riga per prova; una prova con più materie dà una riga per materia, con la sua soglia
        // (le materie non si sommano): medie, migliore e superate si contano sulle righe
        let mut rows: Vec<SimRowVM> = Vec::new();
        let mut scores: Vec<(f64, f64)> = Vec::new();
        let mut passed = 0;
        for s in &list {
            let subj = s.by_subject(&self.content, &rules);
            if subj.len() > 1 {
                for x in &subj {
                    scores.push((x.score.points, x.score.max.max(1.0)));
                    passed += usize::from(x.score.passed == Some(true));
                }
                rows.extend(self.subject_rows(s, true));
                continue;
            }
            let sc = s.score.clone().unwrap_or_default();
            scores.push((sc.points, sc.max.max(1.0)));
            passed += usize::from(sc.passed == Some(true));
            let at = s.ended_at.with_timezone(&Local);
            rows.push(SimRowVM {
                id: ss(&s.id),
                date: ss(at.format("%d/%m/%Y · %H:%M").to_string()),
                title: ss(self.sim_title(s)),
                points: ss(format!("{} / {}", it1(sc.points), it1(sc.max))),
                frac: (sc.points / sc.max.max(1.0)).clamp(0.0, 1.0) as f32,
                has_pass: sc.passed.is_some(),
                passed: sc.passed == Some(true),
                sources: ss(self.sim_sources_of(s)),
                detail: ss(format!(
                    "{} · {}{}{}",
                    outcome(&sc),
                    time_of((s.ended_at - s.started_at).num_seconds().max(0) as f64),
                    of_minutes(s.minutes.unwrap_or(0)),
                    sim_weights_note(s)
                )),
            });
        }
        let m = scores.len();
        let same_max = scores.windows(2).all(|w| (w[0].1 - w[1].1).abs() < 1e-9);
        let avg_frac = if m == 0 { 0.0 } else { scores.iter().map(|(p, m)| p / m).sum::<f64>() / m as f64 };
        let avg = if m == 0 {
            String::new()
        } else if same_max {
            let mean = scores.iter().map(|(p, _)| p).sum::<f64>() / m as f64;
            format!("{} / {}", it1(mean), it1(scores[0].1))
        } else {
            format!("{:.0}%", avg_frac * 100.0)
        };
        let best = scores
            .iter()
            .max_by(|a, b| (a.0 / a.1).total_cmp(&(b.0 / b.1)))
            .map(|(p, mx)| format!("{} / {}", it1(*p), it1(*mx)))
            .unwrap_or_default();
        let secs: Vec<i64> = list.iter().map(|s| (s.ended_at - s.started_at).num_seconds().max(0)).collect();
        let avg_time = if n == 0 { 0.0 } else { secs.iter().sum::<i64>() as f64 / n as f64 };
        let summary = if n == 0 {
            "Nessuna simulazione ancora".to_string()
        } else {
            format!("{n} {} · media {avg} · migliore {best}", if n == 1 { "simulazione" } else { "simulazioni" })
        };
        let details = if n == 0 {
            String::new()
        } else {
            format!(
                "Superate {passed} su {m}{} · media {:.0}% dei punti · durata media {}",
                if m > n { " (per materia)" } else { "" },
                avg_frac * 100.0,
                hm(avg_time)
            )
        };
        // andamento: dalla più vecchia alla più recente
        let bars: Vec<f32> = rows.iter().take(BARS).rev().map(|r| r.frac).collect();
        let pass_frac = if rules.questions > 0 {
            let max = rules.questions as f64 * rules.correct;
            if max > 0.0 {
                (rules.pass / max).clamp(0.0, 1.0) as f32
            } else {
                0.0
            }
        } else {
            0.0
        };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_sim_count(n as i32);
        st.set_sim_summary(ss(summary));
        st.set_sim_avg(ss(&avg));
        st.set_sim_details(ss(details));
        st.set_sim_rows(model(rows));
        st.set_sim_bars(model(bars));
        // la soglia è in proporzione alle domande: la riga vale per prove di ogni lunghezza
        st.set_sim_pass_frac(pass_frac);
        self.refresh_sim_shape();
        self.refresh_sim_src();
        self.refresh_sim_w();
    }

    /// Riapre una simulazione del registro nella pagina dei risultati.
    pub(super) fn simlog_open(&mut self, id: &str) {
        let Some(s) = self.sessions.iter().find(|s| s.id == id).cloned() else { return };
        let title = self.sim_title(&s);
        // le risposte registrate usano le lettere originali: niente rimescolamento da applicare
        self.result_perm.clear();
        self.results_from_log = true;
        self.show_results(&s, &title);
    }
}

/// « · pesi a mano» se la prova non ha usato (solo) i pesi del pacchetto.
fn sim_weights_note(s: &Session) -> String {
    use prep_core::simweights::Mode;
    let modes: Vec<Mode> = s.weights.values().map(|w| w.mode).collect();
    if modes.iter().all(|m| *m == Mode::Pacchetto) {
        String::new()
    } else if modes.iter().all(|m| *m == Mode::Caso) {
        " · pesi a caso".into()
    } else if modes.iter().all(|m| *m == Mode::Mano) {
        " · pesi a mano".into()
    } else {
        " · pesi per materia".into()
    }
}

/// «1 h 05 min», «42 min».
fn hm(secs: f64) -> String {
    let m = (secs / 60.0).round() as i64;
    if m >= 60 {
        format!("{} h {:02} min", m / 60, m % 60)
    } else {
        format!("{m} min")
    }
}
