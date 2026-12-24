//! Calendario comune (vedi `prep_core::calendar`): i piani e gli appelli di tutti gli esami in un
//! mese, il giorno toccato, «Alleggerisci» e le ore libere. Gli esami non aperti si leggono uno
//! alla volta e se ne tengono solo le righe.

use super::agenda::rgb;
use super::goals::MESI_IT;
use super::*;
use crate::{CalBarVM, CalCellVM, CalDayVM, CalExamVM, CalItemVM, CalNoteVM, CalRowVM, PlMinVM};
use chrono::{Datelike, Duration};
use prep_core::agenda::{Accepted, Call, Free};
use prep_core::calendar::{self, Days, Item, What};
use prep_core::plan::Goals;
use prep_core::schedule::{self, day_key, Schedule, PLAN_DIR};
use std::collections::BTreeMap;

const WD: [&str; 7] = schedule::WEEKDAYS;
/// Giorni proposti per spostare qualcosa.
const CHOICES: usize = 10;
/// Ore proposte finché non si sa niente (minuti).
const GUESS: u32 = 120;

#[derive(Default)]
pub(super) struct Cal {
    /// mesi da quello di oggi
    month: i32,
    day: Option<NaiveDate>,
    /// pacchetto → righe del suo piano
    plans: BTreeMap<String, Days>,
    /// pacchetti ancora da leggere
    queue: Vec<String>,
    timer: slint::Timer,
    /// foglio «sposta»: quale argomento e dove
    pick: usize,
    to: Option<NaiveDate>,
    /// pagina da cui si è aperto
    back: i32,
}

/// Un argomento del giorno aperto, con l'esame a cui appartiene.
struct Row {
    /// voce dell'agenda
    exam: String,
    pack: String,
    item: Item,
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn wd(d: NaiveDate) -> usize {
    d.weekday().num_days_from_monday() as usize
}

/// Primo giorno del mese a `off` mesi da oggi.
fn month_at(off: i32) -> NaiveDate {
    let t = today();
    let m = t.year() * 12 + t.month0() as i32 + off;
    NaiveDate::from_ymd_opt(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, 1).unwrap_or(t)
}

/// La prima parola che dice qualcosa: nella casella di un giorno c'è poco posto.
fn short(name: &str) -> String {
    name.split_whitespace().find(|w| w.chars().count() > 3).unwrap_or(name).to_string()
}

/// Il tempo di troppo dentro la cella del giorno, stretta: «1 h 30», «45 min».
fn tempo_cella(m: u32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

impl Ctrl {
    // ---------- lettura dei piani ----------

    /// Legge un esame installato: archivio, contenuto, storico e secondi a domanda. `None` se non
    /// ha un contenuto leggibile.
    fn with_exam<R>(&self, pack: &str, f: impl FnOnce(&Store, &Content, &History, f64) -> R) -> Option<R> {
        if pack == self.exams.active {
            return Some(f(&self.store, &self.content, &self.history, calendar::pace(self.progress.avg_secs)));
        }
        let store = self.exam_store(pack);
        let files = store.content_files(&[]);
        let content = Content::from_files(files.iter().map(|(a, b)| (a.as_str(), b.as_str())));
        content.syllabus.as_ref()?;
        let history = build_history(&store.sessions().0);
        let secs = calendar::pace(compute(&content, &history, None).avg_secs);
        Some(f(&store, &content, &history, secs))
    }

    /// Le righe del piano di un esame, dal mese scorso in poi.
    fn cal_read(&self, pack: &str) -> Days {
        // senza un piano non serve aprire il contenuto
        let dir = self.exam_store(pack).mirror_path(PLAN_DIR);
        if dir.is_none_or(|d| vfs::list_dir(&d).is_empty()) {
            return Days::new();
        }
        self.with_exam(pack, |store, content, history, secs| {
            let s = Schedule::latest(store, content, Utc::now());
            s.map(|s| calendar::days(content, &s, history, secs, month_at(-1), today())).unwrap_or_default()
        })
        .unwrap_or_default()
    }

    /// Minuti previsti in un giorno dagli altri esami, per chi ridistribuisce i giorni saltati di
    /// quello aperto.
    pub(super) fn busy_elsewhere(&self) -> BTreeMap<NaiveDate, u32> {
        let mut out = BTreeMap::new();
        for (_, pack) in self.cal_exams().into_iter().filter(|(_, p)| !p.is_empty() && *p != self.exams.active) {
            for (d, v) in self.cal_read(&pack) {
                *out.entry(d).or_default() += v.iter().map(|i| i.minutes).sum::<u32>();
            }
        }
        out
    }

    /// Esami ancora da dare: (voce, pacchetto).
    fn cal_exams(&self) -> Vec<(String, String)> {
        let open = |e: &&(&str, &prep_core::agenda::Exam)| e.1.passed.is_empty();
        self.ag_listed().iter().filter(open).map(|(k, e)| (k.to_string(), e.pack.clone())).collect()
    }

    // ---------- pagina ----------

    pub(super) fn cal_open(&mut self) {
        let page = self.ui().global::<AppState>().get_page();
        if page != P_CAL {
            self.cal.back = page;
        }
        self.cal.month = 0;
        self.cal.day = Some(today());
        self.cal_reload();
        self.set_page(P_CAL);
    }

    pub(super) fn cal_close(&mut self) {
        self.cal.timer.stop();
        self.cal.queue.clear();
        let back = self.cal.back;
        if back == P_GOALS {
            self.refresh_plan();
            self.set_page(back);
        } else {
            self.go_tab(0);
        }
    }

    /// Rilegge tutto: subito l'esame aperto, gli altri uno per volta con la pagina già visibile.
    pub(super) fn cal_reload(&mut self) {
        let active = self.exams.active.clone();
        let packs: Vec<String> = self.cal_exams().into_iter().map(|(_, p)| p).filter(|p| !p.is_empty()).collect();
        self.cal.plans.retain(|p, _| packs.contains(p));
        if packs.contains(&active) {
            let d = self.cal_read(&active);
            self.cal.plans.insert(active.clone(), d);
        }
        self.cal.queue = packs.into_iter().filter(|p| *p != active).collect();
        self.refresh_cal();
        if !self.cal.queue.is_empty() {
            let ms = std::time::Duration::from_millis(60);
            self.cal.timer.start(slint::TimerMode::Repeated, ms, || with_ctrl(|c| c.cal_next()));
        }
    }

    fn cal_next(&mut self) {
        match self.cal.queue.pop() {
            Some(p) => {
                let d = self.cal_read(&p);
                self.cal.plans.insert(p, d);
                self.refresh_cal();
            }
            None => self.cal.timer.stop(),
        }
    }

    /// Qualcosa è cambiato fuori dal calendario (sincronizzazione, appelli): se lo si sta
    /// guardando si rilegge.
    pub(super) fn cal_changed(&mut self) {
        if self.ui().global::<AppState>().get_page() == P_CAL {
            self.cal_reload();
        }
    }

    pub(super) fn cal_month(&mut self, by: i32) {
        self.cal.month = (self.cal.month + by.signum()).clamp(-1, 18);
        let first = month_at(self.cal.month);
        // il giorno mostrato sotto resta nel mese che si guarda
        self.cal.day = Some(if self.cal.month == 0 { today() } else { first });
        self.refresh_cal();
    }

    pub(super) fn cal_pick(&mut self, key: &str) {
        if let Some(d) = prep_core::agenda::day(key) {
            self.cal.day = Some(d);
            self.refresh_cal();
        }
    }

    /// «+»: un appello nuovo nel giorno toccato, se deve ancora venire.
    pub(super) fn cal_add(&mut self) {
        self.ag_quick("", "", self.cal.day.filter(|d| *d > today()));
    }

    // ---------- conti di un giorno ----------

    fn cal_rows(&self, d: NaiveDate) -> Vec<Row> {
        let mut out = Vec::new();
        for (exam, pack) in self.cal_exams() {
            let items = self.cal.plans.get(&pack).and_then(|p| p.get(&d)).into_iter().flatten();
            out.extend(items.map(|i| Row { exam: exam.clone(), pack: pack.clone(), item: i.clone() }));
        }
        out
    }

    /// Minuti al giorno dal cronometro, se i giorni di studio bastano.
    fn cal_usual(&self) -> Option<[u32; 7]> {
        let log = self.study_log.combined();
        calendar::usual(|d| log.day(d), today())
    }

    /// Minuti di troppo. Con la sola media del cronometro si avvisa solo se quel giorno ci sono
    /// più esami: un piano più pesante del solito, da solo, non è una sovrapposizione.
    fn cal_over(&self, d: NaiveDate, rows: &[Row], usual: Option<[u32; 7]>) -> u32 {
        if d < today() {
            return 0;
        }
        let set = self.agenda.free.as_ref().is_some_and(|f| !f.auto);
        let many = rows.iter().any(|r| r.exam != rows[0].exam);
        if !set && !many {
            return 0;
        }
        self.agenda.over(d, rows.iter().map(|r| r.item.minutes).sum(), usual)
    }

    /// L'appello a cui si punta di ogni esame da dare: (voce, nome, giorno).
    fn cal_aims(&self) -> Vec<(String, String, NaiveDate)> {
        let of = |(k, _): &(String, String)| {
            let e = self.agenda.exams.get(k)?;
            Some((k.clone(), e.name.clone(), e.aim(today())?.1.day()?))
        };
        self.cal_exams().iter().filter_map(of).collect()
    }

    // ---------- disegno ----------

    pub(super) fn refresh_cal(&self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let today = today();
        let usual = self.cal_usual();
        let first = month_at(self.cal.month);
        let next = (first + Duration::days(32)).with_day(1).unwrap_or(first);
        let grid = first - Duration::days(wd(first) as i64);
        let weeks = ((next - grid).num_days() + 6) / 7;
        let exams = self.cal_exams();
        let col = |k: &str| rgb(self.ag_color(k));
        let name = |k: &str| self.agenda.exams.get(k).map(|e| e.name.clone()).unwrap_or_default();
        // appelli per giorno (anche quelli oltre il prossimo)
        let mut calls: BTreeMap<NaiveDate, Vec<(String, String, Call)>> = BTreeMap::new();
        for (k, _) in &exams {
            for (id, c) in self.agenda.exams.get(k).map(|e| e.calls()).unwrap_or_default() {
                if let Some(d) = c.day() {
                    calls.entry(d).or_default().push((k.clone(), id.to_string(), c.clone()));
                }
            }
        }
        let per_exam = |rows: &[Row]| {
            let mut v: Vec<(String, u32)> = Vec::new();
            for r in rows {
                match v.iter_mut().find(|x| x.0 == r.exam) {
                    Some(x) => x.1 += r.item.minutes,
                    None => v.push((r.exam.clone(), r.item.minutes)),
                }
            }
            v
        };
        let all: Vec<Vec<Row>> = (0..weeks * 7).map(|k| self.cal_rows(grid + Duration::days(k))).collect();
        let max = all.iter().flat_map(|r| per_exam(r)).map(|x| x.1).max().unwrap_or(1).max(60);
        let mut shown: Vec<String> = Vec::new();
        let cells: Vec<CalCellVM> = all
            .iter()
            .enumerate()
            .map(|(k, rows)| {
                let d = grid + Duration::days(k as i64);
                let inside = d >= first && d < next;
                if !inside {
                    return CalCellVM::default();
                }
                let by = per_exam(rows);
                let call = calls.get(&d);
                for k in by.iter().map(|x| &x.0).chain(call.into_iter().flatten().map(|x| &x.0)) {
                    if !shown.contains(k) {
                        shown.push(k.clone());
                    }
                }
                let bar =
                    |x: &(String, u32)| CalBarVM { color: col(&x.0), frac: (x.1 as f32 / max as f32).clamp(0.2, 1.0) };
                let over = self.cal_over(d, rows, usual);
                CalCellVM {
                    key: ss(day_key(d)),
                    day: d.day() as i32,
                    inside,
                    today: d == today,
                    past: d < today,
                    sel: self.cal.day == Some(d),
                    over: ss(if over > 0 { format!("+{}", tempo_cella(over)) } else { String::new() }),
                    bars: model(by.iter().take(4).map(bar).collect()),
                    call: ss(call.map_or(String::new(), |v| match v.len() {
                        1 => short(&name(&v[0].0)),
                        n => format!("{n} appelli"),
                    })),
                    call_color: call.map_or(rgb(0), |v| col(&v[0].0)),
                }
            })
            .collect();
        let year = if first.year() == today.year() { String::new() } else { format!(" {}", first.year()) };
        let m = MESI_IT[first.month0() as usize];
        st.set_cal_title(ss(format!("{}{}{year}", m[..1].to_uppercase(), &m[1..])));
        if let Some(m) = sync_model(st.get_cal_cells(), cells) {
            st.set_cal_cells(m);
        }
        // sempre nello stesso ordine, qualunque sia il primo giorno del mese
        shown.sort_by_key(|k| exams.iter().position(|(e, _)| e == k));
        let legend = |k: &String| CalExamVM { id: ss(k), name: ss(short(&name(k))), color: col(k), on: false };
        st.set_cal_legend(model(shown.iter().map(legend).collect()));

        // il giorno toccato
        let d = self.cal.day.unwrap_or(today);
        let rows = self.cal_rows(d);
        let total: u32 = rows.iter().map(|r| r.item.minutes).sum();
        let over = self.cal_over(d, &rows, usual);
        let n = (d - today).num_days();
        let far = match n {
            0 => "oggi".to_string(),
            1 => "domani".into(),
            n if n > 1 => format!("tra {n} giorni"),
            _ => String::new(),
        };
        let set = self.agenda.free.as_ref().is_some_and(|f| !f.auto);
        let free = self.agenda.free_on(d, usual).filter(|_| (set || over > 0) && d >= today);
        st.set_cal_d_title(ss(format!("{} {}", WD[wd(d)], d.day())));
        st.set_cal_d_sub(ss(match (total, free) {
            (0, _) => far,
            (t, Some(f)) => format!("{} su {} libere", super::tempo(t), super::tempo(f)),
            (t, None) => super::tempo(t),
        }));
        let mut out: Vec<CalRowVM> = Vec::new();
        for (k, id, c) in calls.get(&d).into_iter().flatten() {
            let kind = c.kind.label().to_lowercase();
            out.push(CalRowVM {
                kind: 1,
                exam: ss(k),
                call: ss(id),
                color: col(k),
                title: ss([name(k), kind].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")),
                sub: ss(match (c.time.is_empty(), c.label.is_empty()) {
                    (false, _) => format!("Appello · ore {}", c.time),
                    (true, true) => "Appello".into(),
                    _ => c.label.clone(),
                }),
                time: ss(""),
            });
            if let Some(e) = prep_core::agenda::day(&c.enroll).filter(|e| *e >= today) {
                out.push(CalRowVM {
                    kind: 2,
                    title: ss(format!("Iscriviti entro il {} {}", e.day(), MESI_IT[e.month0() as usize])),
                    ..Default::default()
                });
            }
        }
        let enroll = day_key(d);
        for (k, _, _) in calls.values().flatten().filter(|(_, _, c)| c.enroll == enroll) {
            let title = format!("Ultimo giorno per iscriversi: {}", name(k));
            out.push(CalRowVM { kind: 2, title: ss(title), ..Default::default() });
        }
        for (k, min) in per_exam(&rows) {
            let mine: Vec<&Row> = rows.iter().filter(|r| r.exam == k).collect();
            let names: Vec<&str> = mine.iter().map(|r| r.item.name.as_str()).collect();
            let late = d < today && mine.iter().any(|r| r.item.what == What::Topic && !r.item.done);
            let done = mine.iter().all(|r| r.item.done || r.item.what != What::Topic) && d <= today;
            let sub = match (late, done) {
                (true, _) => format!("{} · da recuperare", name(&k)),
                (_, true) => format!("{} · fatto", name(&k)),
                _ => name(&k),
            };
            let movable = d >= today && mine.iter().any(|r| r.item.what == What::Topic);
            out.push(CalRowVM {
                kind: if movable { 3 } else { 0 },
                exam: ss(&k),
                call: ss(""),
                color: col(&k),
                // il primo argomento e quanti altri: gli altri si vedono toccando la riga
                title: ss(match names.len() {
                    0 | 1 => names.join(""),
                    n => format!("{} +{}", names[0], n - 1),
                }),
                sub: ss(sub),
                time: ss(super::tempo(min)),
            });
        }
        st.set_cal_rows(model(out));
        st.set_cal_d_over(ss(if over > 0 { format!("{} di troppo", super::tempo(over)) } else { String::new() }));

        // sotto: appelli vicini ed esami senza giorno
        let aims = self.cal_aims();
        let pairs: Vec<(String, NaiveDate)> = aims.iter().map(|a| (short(&a.1), a.2)).collect();
        let mut notes: Vec<CalNoteVM> = calendar::near(&pairs)
            .into_iter()
            .map(|(a, b, n)| CalNoteVM {
                exam: ss(""),
                alert: n == 0,
                text: ss(match n {
                    0 => format!("{a} e {b} sono lo stesso giorno"),
                    1 => format!("1 giorno tra {a} e {b}"),
                    n => format!("{n} giorni tra {a} e {b}"),
                }),
            })
            .collect();
        for (k, _) in exams.iter().filter(|(k, _)| !aims.iter().any(|a| a.0 == *k)) {
            notes.push(CalNoteVM { exam: ss(k), alert: false, text: ss(format!("{}: data da decidere", name(k))) });
        }
        st.set_cal_notes(model(notes));
        self.refresh_cal_move();
        self.refresh_cal_time();
    }

    // ---------- spostare e alleggerire ----------

    /// Gli argomenti del giorno aperto che si possono spostare.
    fn cal_movable(&self) -> Vec<Row> {
        let mut v = self.cal_rows(self.cal.day.unwrap_or_else(today));
        v.retain(|r| r.item.what == What::Topic);
        v
    }

    /// Giorni verso cui spostare un argomento: (giorno, minuti previsti, ore libere).
    fn cal_choices(&self, r: &Row) -> Vec<(NaiveDate, u32, Option<u32>)> {
        let d = self.cal.day.unwrap_or_else(today);
        let usual = self.cal_usual();
        let aim = self.cal_aims().into_iter().find(|a| a.0 == r.exam).map(|a| a.2);
        let start = today().max(d - Duration::days(2));
        // dopo l'appello non serve più
        (0..21)
            .map(|k| start + Duration::days(k))
            .filter(|x| *x != d && aim.is_none_or(|a| *x < a || d >= a))
            .take(CHOICES)
            .map(|x| (x, self.cal_rows(x).iter().map(|r| r.item.minutes).sum(), self.agenda.free_on(x, usual)))
            .collect()
    }

    /// Apre il foglio sul primo argomento di `exam` (vuoto: il primo del giorno).
    pub(super) fn cal_move_open(&mut self, exam: &str) {
        let v = self.cal_movable();
        if v.is_empty() {
            return;
        }
        self.cal_move_pick(v.iter().position(|r| r.exam == exam).unwrap_or(0) as i32);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_cal_mv_open(true);
        st.set_sheet_open(true);
    }

    /// Sceglie l'argomento e, di partenza, il primo giorno dopo in cui ci sta.
    pub(super) fn cal_move_pick(&mut self, i: i32) {
        let v = self.cal_movable();
        let Some(r) = v.get(i.max(0) as usize) else { return };
        let d = self.cal.day.unwrap_or_else(today);
        let c = self.cal_choices(r);
        let fits = |x: &&(NaiveDate, u32, Option<u32>)| {
            x.0 > d && !self.cal_rest(x.0) && x.2.is_none_or(|f| x.1 + r.item.minutes <= f)
        };
        let to = c.iter().find(fits).or_else(|| c.iter().find(|x| x.0 > d)).or(c.first()).map(|x| x.0);
        self.cal.pick = i.max(0) as usize;
        self.cal.to = to;
        self.refresh_cal_move();
    }

    pub(super) fn cal_move_to(&mut self, key: &str) {
        self.cal.to = prep_core::agenda::day(key);
        self.refresh_cal_move();
    }

    fn cal_rest(&self, d: NaiveDate) -> bool {
        self.nudge().rests(d)
    }

    fn refresh_cal_move(&self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let d = self.cal.day.unwrap_or_else(today);
        let v = self.cal_movable();
        let items = v.iter().enumerate().map(|(i, r)| CalItemVM {
            color: rgb(self.ag_color(&r.exam)),
            name: ss(&r.item.name),
            time: ss(super::tempo(r.item.minutes)),
            on: i == self.cal.pick,
        });
        st.set_cal_mv_items(model(items.collect()));
        let Some(r) = v.get(self.cal.pick) else { return };
        let choices = self.cal_choices(r);
        let days = choices.iter().map(|(x, busy, free)| CalDayVM {
            key: ss(day_key(*x)),
            label: ss(format!("{} {}", &WD[wd(*x)][..3], x.day())),
            sub: ss(if self.cal_rest(*x) {
                "riposo".into()
            } else {
                match free {
                    Some(f) if f > busy => format!("{} libere", super::tempo(f - busy)),
                    Some(_) => "pieno".into(),
                    None if *busy > 0 => super::tempo(*busy),
                    None => "vuoto".into(),
                }
            }),
            on: self.cal.to == Some(*x),
        });
        st.set_cal_mv_days(model(days.collect()));
        let rows = self.cal_rows(d);
        let total: u32 = rows.iter().map(|r| r.item.minutes).sum();
        let free = self.agenda.free_on(d, self.cal_usual());
        let left = total - r.item.minutes;
        // il giorno d'arrivo che si riempie troppo si dice prima
        let dest = choices.iter().find(|x| Some(x.0) == self.cal.to);
        let full =
            dest.and_then(|(x, busy, f)| f.map(|f| (*x, busy + r.item.minutes, f))).filter(|(_, m, f)| m >= &(f + 15));
        let (text, ok) = match (full, free) {
            (Some((x, m, f)), _) => (format!("{} va a {} su {}", WD[wd(x)], super::tempo(m), super::tempo(f)), false),
            (_, Some(f)) if total > f => (
                format!(
                    "{} {} a {} su {}",
                    WD[wd(d)],
                    if left < f + 15 { "torna" } else { "resta" },
                    super::tempo(left),
                    super::tempo(f)
                ),
                left < f + 15,
            ),
            _ => (String::new(), true),
        };
        st.set_cal_mv_check(ss(text));
        st.set_cal_mv_ok(ok);
        st.set_cal_mv_go(ss(match self.cal.to {
            Some(x) => format!("Sposta a {} {}", WD[wd(x)].to_lowercase(), x.day()),
            None => "Scegli un giorno".into(),
        }));
        st.set_cal_mv_can(self.cal.to.is_some());
        st.set_cal_mv_half(r.item.questions >= 2);
    }

    fn cal_move_close(&self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_cal_mv_open(false);
        st.set_sheet_open(false);
    }

    /// Sposta l'argomento scelto (o metà) nel piano del suo esame.
    pub(super) fn cal_move_go(&mut self, half: bool) {
        let v = self.cal_movable();
        let (Some(r), Some(to)) = (v.get(self.cal.pick), self.cal.to) else { return };
        let d = self.cal.day.unwrap_or_else(today);
        let (pack, topic) = (r.pack.clone(), r.item.topic.clone());
        // il foglio di un giorno del piano aperto prima: le sue modifiche contano
        self.plan_commit();
        let done = self.with_exam(&pack, |store, content, history, secs| {
            let mut s = Schedule::latest(store, content, Utc::now())?;
            if !calendar::shift(&mut s, &topic, d, to, half) {
                return None;
            }
            if let Err(e) = s.record(store, content, "app") {
                return Some(Err(e.to_string()));
            }
            let now = today();
            // gli obiettivi di oggi di un esame chiuso: si rifanno solo se c'erano già
            if (d == now || to == now) && pack != self.exams.active && Goals::latest(store, now).is_some() {
                if let Some(mut g) = Goals::from_plan(&s, content, now) {
                    let _ = g.record_from_plan(store);
                }
            }
            Some(Ok((calendar::days(content, &s, history, secs, month_at(-1), now), s)))
        });
        match done.flatten() {
            Some(Ok((days, s))) => {
                if pack == self.exams.active {
                    self.sched = Some(s);
                    if d == today() || to == today() {
                        self.plan_sync_today_force();
                        self.refresh_goals();
                    }
                }
                self.cal.plans.insert(pack, days);
                self.cal_move_close();
                self.toast(format!(
                    "{} a {} {}",
                    if half { "Metà spostata" } else { "Spostato" },
                    WD[wd(to)].to_lowercase(),
                    to.day()
                ));
            }
            Some(Err(e)) => self.toast(format!("Errore: {e}")),
            None => self.toast("Questo argomento non è più nel piano"),
        }
        self.refresh_cal();
    }

    /// «Lascia così»: quel giorno non avvisa più, finché le ore non aumentano.
    pub(super) fn cal_keep(&mut self) {
        let d = self.cal.day.unwrap_or_else(today);
        let minutes = self.cal_rows(d).iter().map(|r| r.item.minutes).sum();
        self.agenda.accepted.insert(day_key(d), Accepted { minutes, at: Self::now_secs() });
        self.cal_move_close();
        self.agenda_saved();
        self.refresh_cal();
    }

    // ---------- ore libere ----------

    /// Ore libere scelte (lunedì..domenica), nel modo del piano: 5 minuti = riposo.
    pub(super) fn free_week(&self) -> Option<[u32; 7]> {
        self.agenda.free.as_ref().filter(|f| !f.auto).map(|f| f.minutes.map(|m| m.max(5)))
    }

    pub(super) fn free_set(&mut self, minutes: [u32; 7], auto: bool) {
        let at = Self::now_secs().max(self.agenda.free.as_ref().map_or(0, |f| f.at) + 1);
        self.agenda.free = Some(Free { auto, minutes, at });
        self.agenda_saved();
    }

    /// Da dove partono i − e i +: ore scelte, media del cronometro, o due ore nei giorni di studio.
    fn cal_free_base(&self) -> [u32; 7] {
        let monday = today() - Duration::days(wd(today()) as i64);
        let guess = |i: usize| if self.cal_rest(monday + Duration::days(i as i64)) { 0 } else { GUESS };
        let set = self.agenda.free.as_ref().filter(|f| !f.auto).map(|f| f.minutes);
        set.or(self.cal_usual()).unwrap_or(std::array::from_fn(guess))
    }

    pub(super) fn cal_time_open(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        self.refresh_cal_time();
        st.set_cal_tm_open(true);
        st.set_sheet_open(true);
    }

    pub(super) fn cal_min(&mut self, i: i32, by: i32) {
        let mut m = self.cal_free_base();
        if let Some(x) = m.get_mut(i.max(0) as usize) {
            *x = (*x as i32 + by).clamp(0, 960) as u32;
        }
        self.free_set(m, false);
        self.refresh_cal();
    }

    pub(super) fn cal_auto(&mut self, on: bool) {
        let m = self.cal_free_base();
        self.free_set(m, on);
        self.refresh_cal();
    }

    fn refresh_cal_time(&self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let auto = self.agenda.free.as_ref().is_none_or(|f| f.auto);
        let usual = self.cal_usual();
        st.set_cal_tm_auto(auto);
        let known = !auto || usual.is_some();
        let base = self.cal_free_base();
        let rows = base.iter().enumerate().map(|(i, m)| PlMinVM {
            label: ss(&WD[i][..3]),
            usual: ss(usual
                .filter(|u| u[i] > 0)
                .map(|u| format!("di solito {}", super::tempo(u[i])))
                .unwrap_or_default()),
            value: ss(match m {
                _ if !known => "—".into(),
                0 => "riposo".into(),
                m => super::tempo(*m),
            }),
        });
        st.set_cal_tm_rows(model(rows.collect()));
    }
}
