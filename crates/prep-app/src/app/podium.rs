//! Podio della squadra all'avvio (dopo l'aggiornamento obbligatorio, prima delle note legali e
//! delle novità): il Gran Premio del mese, il podio della settimana appena finita a tutto schermo e il
//! piccolo avviso di chi ha vinto ieri. Da soli in gara: un riepilogo personale.

use super::locker::abiti_v;
use super::*;
use crate::{Festa, FestaRiga};
use prep_core::podium::{self, Kind, Place};
use prep_px::vittoria::{Chi, Genere};

/// Una cosa da mostrare all'avvio.
pub(super) enum PodShow {
    /// podio a tutto schermo
    Full { title: String, head: String, rows: Vec<FestaRiga>, go: f32, chi: Vec<Chi> },
    /// avviso che scende sopra la Home; `open` = un tocco apre la classifica di ieri
    Toast { kicker: String, title: String, sub: String, chi: Chi, open: bool },
    /// il giorno dopo lo study day: la squadra in volo sulla strada
    Volo {
        title: String,
        head: String,
        rows: Vec<FestaRiga>,
        via: Rc<super::strada::Via>,
        chi: Vec<prep_px::strada::Mezzo>,
        nomi: Vec<String>,
    },
    /// il Gran Premio del mese
    Gp(GpShow),
}

/// Il Gran Premio: chi corre (dal primo all'ultimo) e le scritte.
#[derive(Debug, Clone)]
pub(super) struct GpShow {
    title: String,
    sub: String,
    chi: Vec<Chi>,
    rows: Vec<FestaRiga>,
    win_kicker: String,
    win_name: String,
    win_line: String,
}

/// Il gruppo attivo per le classifiche.
pub(super) struct People {
    group: String,
    pub(super) me: String,
    pub(super) all: Vec<(String, prep_core::group::Status)>,
}

const GIORNI: [&str; 7] = ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"];

/// Tempo come nel podio: «12 h 05′», «45′».
pub(super) fn hmin(secs: u64) -> String {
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

/// Un premiato col mezzo e gli abiti del suo armadietto.
fn chi(p: &Place, me: bool) -> Chi {
    Chi {
        nome: if me { "Tu".into() } else { p.status.name.clone() },
        skin: prep_px::draw::skin_id(&p.status.skin),
        c: p.status.color & 0xff_ffff,
        v: abiti_v(&p.status.abiti),
        me,
    }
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
        // la strada di ieri, se era lo study day
        self.sday_conta(now);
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
        self.festa_stop();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let g = ui.global::<Festa>();
        match self.podium_queue.pop_front() {
            Some((k, PodShow::Full { title, head, rows, go, chi })) => {
                self.podium_cur = Some(k);
                st.set_day_visible(false);
                g.set_pod_title(ss(title));
                g.set_pod_head(ss(head));
                g.set_pod_rows(model(rows));
                g.set_pod_go(go);
                self.festa_start(Genere::Settimana, chi, None);
                st.set_pod_run(st.get_pod_run() + 1);
                st.set_pod_visible(true);
            }
            Some((k, PodShow::Volo { title, head, rows, via, chi, nomi })) => {
                self.podium_cur = Some(k);
                st.set_day_visible(false);
                g.set_pod_title(ss(title));
                g.set_pod_head(ss(head));
                g.set_pod_rows(model(rows));
                g.set_pod_go(3.0);
                g.set_heads(model(vec![]));
                self.festa_start(Genere::Settimana, vec![], Some(super::volo::Volo::new(&via, chi, nomi)));
                st.set_pod_run(st.get_pod_run() + 1);
                st.set_pod_visible(true);
            }
            Some((k, PodShow::Toast { kicker, title, sub, chi, open })) => {
                self.podium_cur = Some(k);
                st.set_pod_visible(false);
                st.set_day_kicker(ss(kicker));
                st.set_day_title(ss(title));
                st.set_day_sub(ss(sub));
                st.set_day_open(open);
                self.festa_start(Genere::Giorno, vec![chi], None);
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
                g.set_gp_title(ss(show.title));
                g.set_gp_sub(ss(show.sub));
                g.set_gp_win_kicker(ss(show.win_kicker));
                g.set_gp_win_name(ss(show.win_name));
                g.set_gp_win_line(ss(show.win_line));
                g.set_gp_rows(model(show.rows));
                self.festa_start(Genere::Mese, show.chi, None);
                g.set_gp_visible(true);
            }
            None => {
                st.set_pod_visible(false);
                st.set_day_visible(false);
                self.intro_next();
                self.sday_offri();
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
    pub(super) fn podium_people(&mut self) -> Option<People> {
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
                    chi: chi(p, true),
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
                    chi: chi(p, true),
                    open: false,
                }),
            };
        }
        match k {
            Kind::Day => {
                if let Some(s) = self.sday_via_di(from).and_then(|v| self.sday_volo(people, v, from, today)) {
                    return Some(s);
                }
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
                    chi: chi(w, me_pos == Some(0)),
                    open: true,
                })
            }
            Kind::Month if v.len() >= 2 && gp_ok => {
                let month = podium::month_name(from);
                let mut rows: Vec<FestaRiga> = v
                    .iter()
                    .enumerate()
                    .map(|(i, p)| riga(i, name(p), format!("{} punti", group::fmt_pts(p.pts)), p.id == me_id))
                    .collect();
                if me_pos.is_none() {
                    rows.push(FestaRiga { rank: ss("–"), ..riga(0, "Tu".into(), "nessuno studio".into(), true) });
                }
                let w = &v[0];
                Some(PodShow::Gp(GpShow {
                    title: format!("GRAN PREMIO DI {}", month.to_uppercase()),
                    sub: format!("{} · {} in gara", people.group, v.len()),
                    chi: v.iter().map(|p| chi(p, p.id == me_id)).collect(),
                    // al massimo 5 righe, per non coprire il vincitore
                    rows: cap_rows(rows, |r| r.me),
                    win_kicker: format!(
                        "{} VINTO {}",
                        if me_pos == Some(0) { "HAI" } else { "HA" },
                        month.to_uppercase()
                    ),
                    win_name: name(w),
                    win_line: format!("{} · {} punti", hmin(w.secs), group::fmt_pts(w.pts)),
                }))
            }
            Kind::Week | Kind::Month => {
                // posizioni guadagnate rispetto al periodo prima
                let prev_pos = {
                    let len = (to - from).num_days() + 1;
                    let (pf, pt) = match k {
                        Kind::Month => podium::range(Kind::Month, from),
                        _ => (from - chrono::Duration::days(len), to - chrono::Duration::days(len)),
                    };
                    rank(pf, pt).iter().position(|p| p.id == me_id)
                };
                // ogni riga compare quando il suo pilota è sul gradino, la propria dopo tutte
                let n = v.len().min(3);
                let arrivo = |i: usize| 1.8 + 0.7 * (n - 1 - i) as f32;
                let linea = |p: &Place| format!("{} · {} punti", hmin(p.secs), group::fmt_pts(p.pts));
                let mut rows: Vec<FestaRiga> = v[..n]
                    .iter()
                    .enumerate()
                    .map(|(i, p)| FestaRiga { at: arrivo(i), ..riga(i, name(p), linea(p), p.id == me_id) })
                    .collect();
                match me_pos {
                    Some(i) => {
                        let mut sub = if i < 3 {
                            "sei sul podio".to_string()
                        } else {
                            format!("a {} punti dal podio", group::fmt_pts((v[2].pts - v[i].pts).ceil()))
                        };
                        if let Some(j) = prev_pos {
                            let d = j as i64 - i as i64;
                            if d != 0 {
                                sub.push_str(&format!(" · {}", plural_pos(d)));
                            }
                        }
                        if i >= n {
                            rows.push(FestaRiga { at: arrivo(0) + 0.6, ..riga(i, "Tu".into(), linea(&v[i]), true) });
                        }
                        if let Some(r) = rows.iter_mut().find(|r| r.me) {
                            r.sub = ss(sub);
                        }
                    }
                    None => rows.push(FestaRiga {
                        rank: ss("–"),
                        sub: ss(if k == Kind::Week {
                            "questa settimana ti aspettiamo in pista"
                        } else {
                            "questo mese ti aspettiamo in pista"
                        }),
                        at: arrivo(0) + 0.6,
                        ..riga(0, "Tu".into(), "nessuno studio".into(), true)
                    }),
                }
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
                    rows,
                    go: arrivo(0) + 1.0,
                    chi: v[..n].iter().map(|p| chi(p, p.id == me_id)).collect(),
                })
            }
        }
    }
}

fn riga(i: usize, name: String, line: String, me: bool) -> FestaRiga {
    FestaRiga { rank: ss(format!("{}°", i + 1)), name: ss(name), line: ss(line), me, ..Default::default() }
}

/// Classifica del Gran Premio in 5 righe al massimo: le prime 5, o le prime 4 e io se sono più giù.
pub(super) fn cap_rows<T>(mut rows: Vec<T>, me: impl Fn(&T) -> bool) -> Vec<T> {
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
