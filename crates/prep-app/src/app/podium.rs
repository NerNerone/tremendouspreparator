//! Podio della squadra all'avvio (dopo l'aggiornamento obbligatorio, prima delle note legali e
//! delle novità): il Gran Premio del mese, il podio della settimana appena finita a tutto schermo e il
//! piccolo avviso di chi ha vinto ieri. Da soli in gara: un riepilogo personale.

use super::*;
use prep_core::podium::{self, Kind, Place};

/// Una cosa da mostrare all'avvio.
#[derive(Debug, Clone)]
pub(super) enum PodShow {
    /// podio a tutto schermo
    Full { title: String, head: String, sub: String, top: Vec<PodVM>, me_rank: String, me_line: String, me_sub: String },
    /// avviso che scende sopra la Home; `open` = un tocco apre la classifica di ieri
    Toast { kicker: String, title: String, sub: String, color: slint::Color, open: bool },
    /// il Gran Premio del mese
    Gp(super::gpview::GpShow),
}

/// Il gruppo attivo per le classifiche.
pub(super) struct People {
    group: String,
    me: String,
    all: Vec<(String, prep_core::group::Status)>,
}

const GIORNI: [&str; 7] = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"];

/// Tempo come nel podio: «12 h 05′», «45′».
fn hmin(secs: u64) -> String {
    let m = secs / 60;
    if m >= 60 {
        format!("{} h {:02}′", m / 60, m % 60)
    } else {
        format!("{m}′")
    }
}

/// «7–13 dicembre», «28 dicembre–3 gennaio».
fn span(from: NaiveDate, to: NaiveDate) -> String {
    use chrono::Datelike;
    if from.month() == to.month() {
        format!("{}–{} {}", from.day(), to.day(), podium::month_name(to))
    } else {
        format!("{} {}–{} {}", from.day(), podium::month_name(from), to.day(), podium::month_name(to))
    }
}

fn color_of(argb: u32) -> slint::Color {
    slint::Color::from_argb_encoded(argb)
}

fn plural_pos(n: i64) -> String {
    if n.abs() == 1 {
        format!("{}1 posizione", if n > 0 { "+" } else { "−" })
    } else {
        format!("{}{} posizioni", if n > 0 { "+" } else { "−" }, n.abs())
    }
}

/// Quanto si aspetta, al più, che arrivino i numeri degli altri prima di mostrare comunque.
const WAIT_SECS: i64 = 20;

impl Ctrl {
    /// All'avvio, e poi finché qualcosa resta in attesa: cosa mostrare oggi, una volta sola per
    /// periodo. Se di qualcuno manca ancora la fine del periodo si aspetta che arrivi (al più
    /// [`WAIT_SECS`]): una classifica sbagliata resterebbe vista per sempre.
    pub(super) fn podium_check(&mut self) {
        if self.podium_cur.is_some() || !self.podium_queue.is_empty() {
            return;
        }
        // prima l'aggiornamento obbligatorio: dopo, l'app riparte e le premiazioni arrivano allora
        if self.ui().global::<AppState>().get_update_required() {
            return;
        }
        let today = Local::now().date_naive();
        let mut s = self.store.settings();
        let due = podium::due(&s.podium_seen, today);
        let now = Utc::now().timestamp();
        let people = if due.is_empty() { None } else { self.podium_people() };
        let Some(people) = people else {
            // niente da mostrare (o nessun gruppo): visto
            self.podium_wait = 0;
            if !due.is_empty() {
                for k in &due {
                    podium::mark_one(&mut s.podium_seen, *k, today);
                }
                let _ = self.store.save_settings(&s);
            }
            return;
        };
        if self.podium_wait == 0 {
            self.podium_wait = now + WAIT_SECS;
        }
        let fresh = due.iter().all(|k| {
            let (from, to) = podium::range(*k, today);
            podium::complete(people.all.iter().filter(|(id, _)| *id != people.me).map(|(_, st)| st), from, to)
        });
        if !fresh && now < self.podium_wait {
            return;
        }
        self.podium_wait = 0;
        let mut shows = std::collections::VecDeque::new();
        // una gara partita e mai arrivata a «Continua» (app chiusa o bloccata): il podio semplice
        let gp_ok = !podium::gp_tried(&s.podium_seen, today);
        for k in due {
            match self.podium_build(&people, k, today, gp_ok) {
                Some(show) => shows.push_back((k, show)),
                None => podium::mark_one(&mut s.podium_seen, k, today),
            }
        }
        let _ = self.store.save_settings(&s);
        self.podium_queue = shows;
        self.podium_next();
    }

    /// In attesa dei numeri degli altri: si riprova appena l'app è libera (una scheda
    /// principale, niente sopra).
    pub(super) fn podium_retry(&mut self) {
        if self.podium_wait == 0 {
            return;
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let free = st.get_page() == tab_page(st.get_tab())
            && !st.get_legal_visible()
            && !st.get_news_visible()
            && !st.get_update_required();
        if free {
            self.podium_check();
            self.intro_next();
        }
    }

    /// Finite le premiazioni (o se non ce n'erano): note legali da accettare e novità
    /// dell'aggiornamento, una volta per apertura.
    pub(super) fn intro_next(&mut self) {
        if self.podium_cur.is_some() || !self.podium_queue.is_empty() || self.podium_wait != 0 {
            return;
        }
        if std::mem::replace(&mut self.intro_done, true) {
            return;
        }
        self.show_legal_if_needed();
        self.news_check();
    }

    /// La prossima cosa in coda (o niente: chiude tutto). Quella appena chiusa resta vista.
    pub(super) fn podium_next(&mut self) {
        if let Some(k) = self.podium_cur.take() {
            let mut s = self.store.settings();
            podium::mark_one(&mut s.podium_seen, k, Local::now().date_naive());
            let _ = self.store.save_settings(&s);
        }
        let ui = self.ui();
        let st = ui.global::<AppState>();
        match self.podium_queue.pop_front() {
            Some((k, PodShow::Full { title, head, sub, top, me_rank, me_line, me_sub })) => {
                self.podium_cur = Some(k);
                st.set_day_visible(false);
                st.set_pod_title(ss(title));
                st.set_pod_head(ss(head));
                st.set_pod_sub(ss(sub));
                st.set_pod_top(model(top));
                st.set_pod_me_rank(ss(me_rank));
                st.set_pod_me_line(ss(me_line));
                st.set_pod_me_sub(ss(me_sub));
                st.set_pod_run(st.get_pod_run() + 1);
                st.set_pod_visible(true);
            }
            Some((k, PodShow::Toast { kicker, title, sub, color, open })) => {
                self.podium_cur = Some(k);
                st.set_pod_visible(false);
                st.set_day_kicker(ss(kicker));
                st.set_day_title(ss(title));
                st.set_day_sub(ss(sub));
                st.set_day_color(color);
                st.set_day_open(open);
                st.set_day_run(st.get_day_run() + 1);
                st.set_day_visible(true);
            }
            Some((k, PodShow::Gp(show))) => {
                self.podium_cur = Some(k);
                let mut s = self.store.settings();
                podium::mark_gp_tried(&mut s.podium_seen, Local::now().date_naive());
                let _ = self.store.save_settings(&s);
                st.set_pod_visible(false);
                st.set_day_visible(false);
                self.gp_start(show);
            }
            None => {
                st.set_pod_visible(false);
                st.set_day_visible(false);
                self.intro_next();
            }
        }
    }

    /// Un tocco sull'avviso di ieri: la classifica di quel giorno in Squadra.
    pub(super) fn podium_open_day(&mut self) {
        self.podium_queue.clear();
        self.podium_next();
        self.gcal_sel = Some(1);
        self.go_tab(2);
        self.refresh_group();
    }

    /// Il gruppo attivo: nome, chi sono io e lo stato di tutti (io per ultimo).
    fn podium_people(&mut self) -> Option<People> {
        let g = self.groups.active()?.clone();
        let now = Utc::now().timestamp();
        let ck = prep_core::group::Clock::local(now);
        let me_dev = self.device_id();
        let me = self.user_id();
        let mine = self.my_combined_status(now, &ck);
        let mut all: Vec<(String, prep_core::group::Status)> = g
            .members
            .iter()
            .filter(|(id, _)| **id != me && **id != me_dev && !g.removed.contains(id))
            .map(|(id, m)| (id.clone(), prep_core::group::combine(&m.device_list(&ck), &ck).0))
            .collect();
        all.push((me.clone(), mine));
        Some(People { group: g.name.clone(), me, all })
    }

    fn podium_build(&self, people: &People, k: Kind, today: NaiveDate, gp_ok: bool) -> Option<PodShow> {
        let (all, me_id) = (&people.all, people.me.as_str());
        let (from, to) = podium::range(k, today);
        let rank = |from: NaiveDate, to: NaiveDate| {
            podium::in_race(podium::standings(all.iter().map(|(i, s)| (i.as_str(), s)), today, from, to))
        };
        let v = rank(from, to);
        let me_pos = v.iter().position(|p| p.id == me_id);
        let others = v.iter().any(|p| p.id != me_id);
        let name = |p: &Place| if p.id == me_id { "Tu".to_string() } else { p.status.name.clone() };
        if !others {
            // da soli: un riepilogo personale (mai per il giorno)
            let p = me_pos.map(|i| &v[i])?;
            let days = {
                let h = p.status.hist.as_ref()?.on(today);
                let mut n = 0;
                let mut d = from;
                while d <= to {
                    let i = (today - d).num_days();
                    if i >= 0 && h.get(i as usize).copied().unwrap_or(0) > 0 {
                        n += 1;
                    }
                    d += chrono::Duration::days(1);
                }
                n
            };
            return match k {
                Kind::Day => None,
                Kind::Week => Some(PodShow::Toast {
                    kicker: format!("LA TUA SETTIMANA · {}", span(from, to).to_uppercase()),
                    title: format!("{} di studio", hmin(p.secs)),
                    sub: format!(
                        "{days} {} su 7 · {} punti",
                        if days == 1 { "giorno" } else { "giorni" },
                        group::fmt_pts(p.pts)
                    ),
                    color: color_of(p.status.color),
                    open: false,
                }),
                Kind::Month => Some(PodShow::Toast {
                    kicker: format!("IL TUO {}", podium::month_name(from).to_uppercase()),
                    title: format!("{} di studio", hmin(p.secs)),
                    sub: format!(
                        "{days} {} di studio · {} punti",
                        if days == 1 { "giorno" } else { "giorni" },
                        group::fmt_pts(p.pts)
                    ),
                    color: color_of(p.status.color),
                    open: false,
                }),
            };
        }
        match k {
            Kind::Day => {
                let w = &v[0];
                use chrono::Datelike;
                let kicker =
                    format!("IERI · {} {}", GIORNI[from.weekday().num_days_from_monday() as usize], from.day())
                        .to_uppercase();
                let mut sub = format!("{} · {} punti", hmin(w.secs), group::fmt_pts(w.pts));
                match me_pos {
                    Some(0) => {
                        let b = &v[1];
                        sub.push_str(&format!(" · 2° {} a {} punti", b.status.name, group::fmt_pts(w.pts - b.pts)));
                    }
                    Some(i) => sub.push_str(&format!(" · tu {}° a {} punti", i + 1, group::fmt_pts(w.pts - v[i].pts))),
                    None => sub.push_str(" · tu non hai studiato"),
                }
                Some(PodShow::Toast {
                    kicker,
                    title: if me_pos == Some(0) {
                        "Hai vinto tu!".into()
                    } else {
                        format!("Ha vinto {}", w.status.name)
                    },
                    sub,
                    color: color_of(w.status.color),
                    open: true,
                })
            }
            Kind::Month if v.len() >= 2 && gp_ok => {
                let month = podium::month_name(from);
                let racers = v.iter().map(|p| (name(p), p.status.color, p.id == me_id)).collect();
                let hours = |secs: u64| {
                    if secs >= 3600 {
                        format!("{} h", (secs as f64 / 3600.0).round())
                    } else {
                        hmin(secs)
                    }
                };
                let mut res: Vec<crate::GpRes> = v
                    .iter()
                    .enumerate()
                    .map(|(i, p)| crate::GpRes {
                        rank: ss((i + 1).to_string()),
                        name: ss(name(p)),
                        line: ss(if i < 3 {
                            format!("{} · {}", hours(p.secs), group::fmt_pts(p.pts))
                        } else {
                            hours(p.secs)
                        }),
                        me: p.id == me_id,
                    })
                    .collect();
                if me_pos.is_none() {
                    res.push(crate::GpRes { rank: ss("–"), name: ss("Tu"), line: ss("nessuno studio"), me: true });
                }
                // al massimo 5 righe, per non coprire le monoposto sul podio
                let res = cap_rows(res, |r| r.me);
                let w = &v[0];
                Some(PodShow::Gp(super::gpview::GpShow {
                    title: format!("GRAN PREMIO DI {}", month.to_uppercase()),
                    sub: format!("{} · {} in gara", people.group, v.len()),
                    racers,
                    res,
                    win_kicker: if me_pos == Some(0) {
                        format!("HAI VINTO {}", month.to_uppercase())
                    } else {
                        format!("CAMPIONE DI {}", month.to_uppercase())
                    },
                    win_name: name(w).to_uppercase(),
                    win_line: format!("{} di studio · {} punti", hours(w.secs), group::fmt_pts(w.pts)),
                }))
            }
            Kind::Week | Kind::Month => {
                let top: Vec<PodVM> = v
                    .iter()
                    .take(3)
                    .map(|p| PodVM {
                        name: ss(name(p)),
                        color: color_of(p.status.color),
                        l1: ss(hmin(p.secs)),
                        l2: ss(format!("{} punti", group::fmt_pts(p.pts))),
                        me: p.id == me_id,
                    })
                    .collect();
                // posizioni guadagnate rispetto al periodo prima
                let prev_pos = {
                    let len = (to - from).num_days() + 1;
                    let (pf, pt) = match k {
                        Kind::Month => podium::range(Kind::Month, from),
                        _ => (from - chrono::Duration::days(len), to - chrono::Duration::days(len)),
                    };
                    rank(pf, pt).iter().position(|p| p.id == me_id)
                };
                let (me_rank, me_line, me_sub) = match me_pos {
                    Some(i) => {
                        let p = &v[i];
                        let mut sub = if i < 3 {
                            "sei sul podio".to_string()
                        } else {
                            format!("a {} punti dal podio", group::fmt_pts((v[2].pts - p.pts).ceil()))
                        };
                        if let Some(j) = prev_pos {
                            let d = j as i64 - i as i64;
                            if d != 0 {
                                sub.push_str(&format!(" · {}", plural_pos(d)));
                            }
                        }
                        (format!("{}°", i + 1), format!("Tu · {} · {} punti", hmin(p.secs), group::fmt_pts(p.pts)), sub)
                    }
                    None => (
                        "–".into(),
                        "Tu · nessuno studio".into(),
                        if k == Kind::Week {
                            "questa settimana ti aspettiamo in pista"
                        } else {
                            "questo mese ti aspettiamo in pista"
                        }
                        .into(),
                    ),
                };
                let (title, head) = match k {
                    Kind::Week => {
                        (format!("SETTIMANA {}", span(from, to).to_uppercase()), "Podio della settimana".into())
                    }
                    _ => {
                        (format!("GRAN PREMIO DI {}", podium::month_name(from).to_uppercase()), "Podio del mese".into())
                    }
                };
                Some(PodShow::Full {
                    title,
                    head,
                    sub: format!("{} · {} in gara", people.group, v.len()),
                    top,
                    me_rank,
                    me_line,
                    me_sub,
                })
            }
        }
    }
}

/// Classifica del Gran Premio in 5 righe al massimo: le prime 5, o le prime 4 e io se sono più giù.
fn cap_rows<T>(mut rows: Vec<T>, me: impl Fn(&T) -> bool) -> Vec<T> {
    const MAX: usize = 5;
    if rows.len() <= MAX {
        return rows;
    }
    match rows.iter().position(&me) {
        Some(i) if i >= MAX => {
            let mine = rows.swap_remove(i);
            rows.truncate(MAX - 1);
            rows.push(mine);
        }
        _ => rows.truncate(MAX),
    }
    rows
}

#[cfg(test)]
mod tests {
    #[test]
    fn race_results_fit_in_five_rows() {
        let v: Vec<u8> = (0..12).collect();
        assert_eq!(super::cap_rows(v.clone(), |&x| x == 9), vec![0, 1, 2, 3, 9]);
        assert_eq!(super::cap_rows(v.clone(), |&x| x == 2), vec![0, 1, 2, 3, 4]);
        assert_eq!(super::cap_rows(v.clone(), |&x| x == 99), vec![0, 1, 2, 3, 4]);
        assert_eq!(super::cap_rows(vec![0u8, 1, 2], |&x| x == 2), vec![0, 1, 2]);
    }

    use super::*;

    #[test]
    fn labels() {
        assert_eq!(hmin(12 * 3600 + 5 * 60 + 30), "12 h 05′");
        assert_eq!(hmin(45 * 60), "45′");
        let d = |m, day| NaiveDate::from_ymd_opt(2026, m, day).unwrap();
        assert_eq!(span(d(12, 7), d(12, 13)), "7–13 dicembre");
        assert_eq!(span(d(11, 30), d(12, 6)), "30 novembre–6 dicembre");
        assert_eq!(plural_pos(2), "+2 posizioni");
        assert_eq!(plural_pos(-1), "−1 posizione");
    }
}
