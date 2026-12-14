//! Obiettivi · Settimana e Mese: il piano giorno per giorno fino all'appello (vedi
//! `prep_core::schedule`). La proposta si applica, se ne chiede un'altra o si ricalcola dal
//! foglio «Il tuo tempo»; un giorno si apre in un foglio dove gli argomenti si spostano su un
//! altro giorno, si tolgono o si aggiungono. Ogni modifica è una nuova versione del piano in
//! `progress/plan/` (la scrive anche l'AI che cura il repository: vale la più recente). Il
//! piano di oggi diventa gli obiettivi di oggi.

use super::*;
use crate::{PlBarVM, PlCellVM, PlChipVM, PlDayVM, PlItemVM, PlMileVM, PlMinVM};
use chrono::{Datelike, Duration};
use prep_core::schedule::{self, Inputs, PlanItem, Schedule};

const WD: [&str; 7] = ["LUN", "MAR", "MER", "GIO", "VEN", "SAB", "DOM"];
const MONTHS: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];

fn hm(m: u32) -> String {
    if m == 0 {
        "—".into()
    } else if m < 60 {
        format!("{m}′")
    } else if m.is_multiple_of(60) {
        format!("{} h", m / 60)
    } else {
        format!("{} h {:02}", m / 60, m % 60)
    }
}

fn parse(k: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(k, "%Y-%m-%d").ok()
}

impl Ctrl {
    /// Appelli futuri (etichetta, giorno), in ordine.
    fn exams_ahead(&self) -> Vec<(String, NaiveDate)> {
        let today = Local::now().date_naive();
        let mut v: Vec<(String, NaiveDate)> = self
            .content
            .syllabus()
            .exam
            .dates
            .iter()
            .filter_map(|d| Some((d.label.clone(), parse(&d.date)?)))
            .filter(|(_, d)| *d >= today)
            .collect();
        v.sort_by_key(|x| x.1);
        v
    }

    /// Secondi per domanda per trasformare domande in minuti.
    fn secs_q(&self) -> f64 {
        if self.progress.avg_secs > 5.0 {
            self.progress.avg_secs.min(240.0)
        } else {
            90.0
        }
    }

    /// Il piano mostrato: la proposta in attesa, altrimenti quello applicato.
    fn shown_plan(&self) -> Option<&Schedule> {
        self.sched_prop.as_ref().or(self.sched.as_ref())
    }

    /// Carica il piano più recente (una volta per apertura della pagina) e ridistribuisce i
    /// giorni saltati; senza piano prepara una proposta.
    pub(super) fn plan_load(&mut self) {
        let now = Utc::now();
        self.sched = Schedule::latest(&self.store, &self.content, now);
        let today = Local::now().date_naive();
        // dopo almeno 2 giorni saltati si chiede come ripartire; altrimenti si sposta in silenzio
        if !self.plan_ask_restart() {
            if let Some(s) = self.sched.as_mut().filter(|s| s.auto) {
                let usual = schedule::usual_minutes(&self.history, today);
                let caps = schedule::effective_minutes(&s.plan_minutes, &usual);
                let secs = if self.progress.avg_secs > 5.0 { self.progress.avg_secs.min(240.0) } else { 90.0 };
                if s.roll_missed(&self.content, &self.history, today, &caps, secs) {
                    let _ = s.record(&self.store, &self.content, "app");
                }
            }
        }
        if self.sched.is_none() && self.sched_prop.is_none() {
            self.plan_propose(0);
        }
        self.plan_sync_today();
    }

    /// Nuova proposta (variante `variant`) con i minuti e i giorni di simulazione scelti.
    pub(super) fn plan_propose(&mut self, variant: u32) {
        let today = Local::now().date_naive();
        let (minutes, sim_days) = match &self.sched {
            Some(s) => (self.plan_minutes.unwrap_or(s.week_minutes), self.plan_sim.unwrap_or(s.sim_days)),
            None => (self.plan_minutes.unwrap_or([0; 7]), self.plan_sim.unwrap_or(3)),
        };
        let inp = Inputs {
            content: &self.content,
            progress: &self.progress,
            history: &self.history,
            today,
            exams: self.exams_ahead(),
            minutes,
            sim_days,
            variant,
        };
        let mut p = schedule::propose(&inp);
        if let Some(s) = &self.sched {
            p.auto = self.plan_auto.unwrap_or(s.auto);
        } else if let Some(a) = self.plan_auto {
            p.auto = a;
        }
        self.sched_variant = variant;
        self.sched_prop = Some(p);
    }

    /// «Applica»: la proposta diventa il piano (una nuova versione) e oggi gli obiettivi.
    pub(super) fn plan_apply(&mut self) {
        let Some(mut p) = self.sched_prop.take() else { return };
        match p.record(&self.store, &self.content, "app") {
            Ok(()) => {
                self.sched = Some(p);
                self.plan_minutes = None;
                self.plan_sim = None;
                self.plan_auto = None;
                self.plan_sync_today_force();
                self.toast("Piano applicato: oggi diventa il tuo piano di oggi");
            }
            Err(e) => {
                self.sched_prop = Some(p);
                self.toast(format!("Errore: {e}"));
            }
        }
        self.refresh_goals();
        self.refresh_plan();
    }

    pub(super) fn plan_sync_today_pub(&mut self) {
        self.plan_sync_today();
    }

    /// Obiettivi di oggi e piano in vigore: quelli presi dal piano seguono la versione più
    /// recente; quelli scelti a mano restano, con l'avviso «Riallinea al piano». La mattina,
    /// senza obiettivi, si aspetta un poco la sincronizzazione appena partita: così non nascono da
    /// un piano vecchio.
    fn plan_sync_today(&mut self) {
        use prep_core::plan::{plan_sync, Goals, PlanSync};
        let today = Local::now().date_naive();
        let goals = Goals::latest(&self.store, today);
        let state = match &self.sched {
            Some(s) => plan_sync(goals.as_ref(), s, &self.content, today),
            None => PlanSync::Keep,
        };
        let waiting = self.syncing && self.sync_since.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(20));
        match state {
            PlanSync::Regenerate if goals.is_none() && waiting => {}
            PlanSync::Regenerate => self.plan_sync_today_force(),
            _ => {}
        }
        self.ui().global::<AppState>().set_goals_diverged(state == PlanSync::Diverged);
    }

    /// Obiettivi di oggi dal piano in vigore (una versione nuova; le vecchie restano).
    fn plan_sync_today_force(&mut self) {
        let today = Local::now().date_naive();
        let Some(mut g) = self.sched.as_ref().and_then(|s| prep_core::plan::Goals::from_plan(s, &self.content, today))
        else {
            return;
        };
        if g.record_from_plan(&self.store).is_ok() {
            self.write_reminder();
        }
    }

    /// Almeno 2 giorni di studio saltati: «Sei stato fermo N giorni. Ricalibro il piano fino
    /// all'appello?». `true` se la domanda è aperta (niente spostamenti finché non si sceglie).
    pub(super) fn plan_ask_restart(&mut self) -> bool {
        let today = Local::now().date_naive();
        let Some(s) = self.sched.as_ref().filter(|s| s.auto) else { return false };
        let n = s.missed_days(&self.content, &self.history, today);
        if n < 2 {
            return false;
        }
        if self.dialog.is_none() {
            self.open_dialog(
                Dialog::Restart,
                &format!("Sei stato fermo {n} giorni"),
                "Ricalibro il piano fino all'appello? Rifaccio i giorni da oggi con i tuoi minuti, \
                 lasciando i giorni di simulazione e di riposo; se il tempo non basta tolgo prima gli \
                 argomenti che pesano meno e quelli già sopra il 70%. Oppure sposto le domande saltate \
                 sui prossimi giorni, dove c'è posto.",
                "Ricalibra",
            );
            self.ui().global::<AppState>().set_dialog_alt(ss("Sposta e basta"));
        }
        true
    }

    /// Scelta dopo la pausa: ricalibrare il piano o spostare le domande saltate.
    pub(super) fn plan_restart(&mut self, recalibrate: bool) {
        let today = Local::now().date_naive();
        let Some(s) = self.sched.clone() else { return };
        let (mut next, rep, by) = if recalibrate {
            let inp = Inputs {
                content: &self.content,
                progress: &self.progress,
                history: &self.history,
                today,
                exams: self.exams_ahead(),
                minutes: s.week_minutes,
                sim_days: s.sim_days,
                variant: 0,
            };
            let (n, rep) = s.restart(&inp);
            (n, rep, "app (ripartenza)")
        } else {
            let mut n = s;
            let usual = schedule::usual_minutes(&self.history, today);
            let caps = schedule::effective_minutes(&n.plan_minutes, &usual);
            let secs = if self.progress.avg_secs > 5.0 { self.progress.avg_secs.min(240.0) } else { 90.0 };
            let rep = n.roll_missed_report(&self.content, &self.history, today, &caps, secs);
            (n, rep, "app")
        };
        if let Err(e) = next.record(&self.store, &self.content, by) {
            self.toast(format!("Errore: {e}"));
            return;
        }
        self.sched = Some(next);
        let cut = match rep.cut {
            0 => "nessuna tagliata".to_string(),
            1 => "1 tagliata".to_string(),
            n => format!("{n} tagliate"),
        };
        self.toast(if recalibrate {
            format!("Piano ricalibrato: {} domande da oggi, {cut}", rep.moved)
        } else {
            format!("Domande saltate: {} spostate, {cut} (non c'era posto)", rep.moved)
        });
        self.refresh_goals();
        if self.ui().global::<AppState>().get_goals_view() > 0 {
            self.refresh_plan();
        }
    }

    /// «Riallinea al piano» negli obiettivi.
    pub(super) fn goals_realign(&mut self) {
        self.plan_sync_today_force();
        self.refresh_goals();
        self.toast("Obiettivi di oggi riallineati al piano");
    }

    /// Dopo una sincronizzazione può essere arrivato un piano nuovo: si rilegge (salvo modifiche
    /// al piano non ancora salvate).
    pub(super) fn plan_after_sync(&mut self) {
        if !self.sched_dirty {
            self.sched = None;
        }
        self.plan_synced = None;
    }

    /// Salva le modifiche fatte a mano al piano (una versione per sessione di modifica).
    pub(super) fn plan_commit(&mut self) {
        if !std::mem::take(&mut self.sched_dirty) {
            return;
        }
        if let Some(s) = self.sched.as_mut() {
            let _ = s.record(&self.store, &self.content, "app");
        }
        let today = Local::now().date_naive();
        if self.sched_day == Some(today) {
            self.plan_sync_today_force();
            self.refresh_goals();
        }
    }

    pub(super) fn plan_view(&mut self, v: i32) {
        self.ui().global::<AppState>().set_goals_view(v);
        if v > 0 {
            self.plan_load();
        }
        self.refresh_plan();
    }

    pub(super) fn plan_shift(&mut self, d: i32) {
        if self.ui().global::<AppState>().get_goals_view() == 2 {
            self.sched_month_off = (self.sched_month_off + d).clamp(-1, 3);
        } else {
            self.sched_week_off = (self.sched_week_off + d).clamp(-1, 12);
        }
        self.refresh_plan();
    }

    /// Apre il foglio del giorno `key` (AAAA-MM-GG).
    pub(super) fn plan_open_day(&mut self, key: &str) {
        let Some(d) = parse(key) else { return };
        // la proposta non si modifica: prima si applica
        if self.sched_prop.is_some() {
            self.toast("Prima applica la proposta, poi puoi cambiare i singoli giorni");
            return;
        }
        if self.sched.is_none() {
            return;
        }
        self.sched_day = Some(d);
        self.ui().global::<AppState>().set_pl_day_open(true);
        self.ui().global::<AppState>().set_sheet_open(true);
        self.refresh_plan();
    }

    pub(super) fn plan_close_day(&mut self) {
        self.ui().global::<AppState>().set_pl_day_open(false);
        self.plan_commit();
        self.sched_day = None;
        self.refresh_plan();
    }

    /// Sposta l'argomento `i` del giorno aperto al giorno `key`.
    pub(super) fn plan_move(&mut self, i: i32, key: &str) {
        let (Some(d), Some(to)) = (self.sched_day, parse(key)) else { return };
        let Some(s) = self.sched.as_mut() else { return };
        let Some(day) = s.days.get_mut(&schedule::day_key(d)) else { return };
        let Some(item) = usize::try_from(i).ok().filter(|i| *i < day.topics.len()).map(|i| day.topics.remove(i)) else {
            return;
        };
        let dest = s.days.entry(schedule::day_key(to)).or_default();
        dest.rest = false;
        match dest.topics.iter_mut().find(|x| x.topic == item.topic) {
            Some(x) => x.questions += item.questions,
            None => dest.topics.push(item),
        }
        self.sched_dirty = true;
        self.toast(format!(
            "Spostato a {} {}",
            WD[to.weekday().num_days_from_monday() as usize].to_lowercase(),
            to.day()
        ));
        self.refresh_plan();
    }

    pub(super) fn plan_remove(&mut self, i: i32) {
        let Some(d) = self.sched_day else { return };
        let Some(day) = self.sched.as_mut().and_then(|s| s.days.get_mut(&schedule::day_key(d))) else { return };
        if let Some(i) = usize::try_from(i).ok().filter(|i| *i < day.topics.len()) {
            day.topics.remove(i);
            self.sched_dirty = true;
        }
        self.refresh_plan();
    }

    /// Aggiunge un argomento al giorno aperto (domande come la media del giorno, almeno 10).
    pub(super) fn plan_add(&mut self, topic: &str) {
        let Some(d) = self.sched_day else { return };
        if self.content.topic(topic).is_none() {
            return;
        }
        let Some(s) = self.sched.as_mut() else { return };
        let day = s.days.entry(schedule::day_key(d)).or_default();
        day.rest = false;
        if !day.topics.iter().any(|x| x.topic == topic) {
            let avg = if day.topics.is_empty() {
                15
            } else {
                day.topics.iter().map(|x| x.questions).sum::<u32>() / day.topics.len() as u32
            };
            day.topics.push(PlanItem { topic: topic.into(), questions: avg.max(10), why: "scelto da te".into() });
            self.sched_dirty = true;
        }
        self.refresh_plan();
    }

    // ---------- «Il tuo tempo» ----------

    pub(super) fn plan_time_open(&mut self) {
        self.ui().global::<AppState>().set_pl_time_open(true);
        self.refresh_plan();
    }

    pub(super) fn plan_min(&mut self, i: i32, delta: i32) {
        let base = self.plan_minutes.or(self.sched.as_ref().map(|s| s.week_minutes)).unwrap_or([0; 7]);
        let today = Local::now().date_naive();
        let usual = schedule::usual_minutes(&self.history, today);
        let eff = schedule::effective_minutes(&base, &usual);
        let mut m = base;
        if let Some(k) = usize::try_from(i).ok().filter(|k| *k < 7) {
            let cur = if m[k] > 0 { m[k] } else { eff[k] } as i32;
            m[k] = (cur + delta).clamp(0, 600) as u32;
            if m[k] == 0 {
                // a zero: «riposo» (5 minuti per distinguerlo da «automatico»)
                m[k] = 5;
            }
        }
        self.plan_minutes = Some(m);
        self.refresh_plan();
    }

    pub(super) fn plan_set_auto(&mut self, on: bool) {
        self.plan_auto = Some(on);
        if let Some(s) = self.sched.as_mut() {
            if s.auto != on {
                s.auto = on;
                self.sched_dirty = true;
            }
        }
        self.refresh_plan();
    }

    pub(super) fn plan_sim(&mut self, delta: i32) {
        let cur = self.plan_sim.or(self.sched.as_ref().map(|s| s.sim_days)).unwrap_or(3) as i32;
        self.plan_sim = Some((cur + delta).clamp(0, 7) as u32);
        self.refresh_plan();
    }

    /// «Ricalcola il piano»: nuova proposta con il tempo scelto (resta da applicare).
    pub(super) fn plan_recalc(&mut self) {
        self.ui().global::<AppState>().set_pl_time_open(false);
        self.plan_commit();
        self.plan_propose(0);
        self.refresh_plan();
    }

    pub(super) fn plan_other(&mut self) {
        let v = self.sched_variant + 1;
        self.plan_propose(v);
        self.refresh_plan();
    }

    /// Scarta la proposta (resta il piano applicato, se c'è).
    pub(super) fn plan_discard(&mut self) {
        if self.sched.is_some() {
            self.sched_prop = None;
        }
        self.refresh_plan();
    }

    // ---------- interfaccia ----------

    fn chips_of(&self, p: &schedule::PlanDay) -> Vec<PlChipVM> {
        let mut out: Vec<PlChipVM> = Vec::new();
        if p.sim {
            out.push(PlChipVM { sn: -2, n: 0, label: ss("simulazione") });
        }
        for i in &p.topics {
            let sn = self.subject_n(&i.topic);
            match out.iter_mut().find(|c| c.sn == sn && sn >= 0) {
                Some(c) => c.n += 1,
                None => out.push(PlChipVM { sn, n: 1, label: ss("") }),
            }
        }
        if p.review > 0 {
            out.push(PlChipVM { sn: -1, n: p.review as i32, label: ss("") });
        }
        if p.rest && p.topics.is_empty() && !p.sim {
            out.push(PlChipVM { sn: -3, n: 0, label: ss("riposo") });
        }
        out
    }

    pub(super) fn refresh_plan(&mut self) {
        let today = Local::now().date_naive();
        let usual = schedule::usual_minutes(&self.history, today);
        let exams = self.exams_ahead();
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let shown = self.shown_plan().cloned();
        // secondi per domanda come li ha usati il piano (minuti del giorno / domande), così i
        // minuti mostrati tornano con quelli della proposta
        // secondi per domanda: il ritmo vero (media delle risposte cronometrate, altrimenti 90 s).
        // Ricavarli dal piano (minuti del giorno / domande) falsava tutto: i giorni leggeri
        // (es. due argomenti di fisica) alzavano la mediana fino a 5 minuti a domanda
        let secs = self.secs_q();
        let has = shown.is_some();
        st.set_pl_has(has);
        // proposta in attesa
        match &self.sched_prop {
            Some(p) => {
                let next = exams.first();
                st.set_pl_prop(true);
                st.set_pl_prop_kicker(ss(match next {
                    Some((l, d)) => {
                        format!("PROPOSTA PER I {} GIORNI AL {}", (*d - today).num_days(), l.to_uppercase())
                    }
                    None => "PROPOSTA PER LE PROSSIME 4 SETTIMANE".to_string(),
                }));
                st.set_pl_prop_title(ss(&p.title));
                st.set_pl_prop_why(ss(&p.why));
            }
            None => st.set_pl_prop(false),
        }
        let minutes_of = |p: &schedule::PlanDay| -> u32 {
            let q = p.topics.iter().map(|i| i.questions).sum::<u32>() + p.review;
            ((q as f64 * secs) / 60.0 / 5.0).round() as u32 * 5
        };
        // settimana
        let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64)
            + Duration::weeks(self.sched_week_off as i64);
        let sunday = monday + Duration::days(6);
        let mut week_min = 0u32;
        let mut week_q = 0u32;
        let mut rows: Vec<PlDayVM> = Vec::new();
        for k in 0..7 {
            let d = monday + Duration::days(k);
            let key = schedule::day_key(d);
            let p = shown.as_ref().and_then(|s| s.day(d)).cloned().unwrap_or_default();
            let planned_q = p.topics.iter().map(|i| i.questions).sum::<u32>() + p.review;
            let mins = minutes_of(&p);
            week_min += mins;
            week_q += planned_q;
            let exam = exams.iter().find(|(_, e)| *e == d).map(|(l, _)| l.clone());
            let done_map =
                if d <= today { prep_core::plan::done_on(&self.content, &self.history, d) } else { Default::default() };
            let done_q: u32 =
                p.topics.iter().map(|i| done_map.get(&i.topic).copied().unwrap_or(0).min(i.questions)).sum();
            let topics_q: u32 = p.topics.iter().map(|i| i.questions).sum();
            let all_done = topics_q > 0 && done_q >= topics_q;
            let wdk = d.weekday().num_days_from_monday() as usize;
            let avail = shown.as_ref().map(|s| s.plan_minutes[wdk]).filter(|m| *m > 0).unwrap_or(usual[wdk]);
            let (sub, frac) = if exam.is_some() {
                ("appello".to_string(), 0.0)
            } else if d < today {
                (
                    if all_done {
                        "fatto".into()
                    } else if topics_q > 0 {
                        format!("{done_q}/{topics_q}")
                    } else {
                        String::new()
                    },
                    if topics_q > 0 { done_q as f32 / topics_q as f32 } else { 0.0 },
                )
            } else if d == today {
                (format!("{done_q} / {topics_q}"), if topics_q > 0 { done_q as f32 / topics_q as f32 } else { 0.0 })
            } else if p.rest && planned_q == 0 {
                ("riposo".into(), 0.0)
            } else {
                (
                    if avail > 0 { format!("di {}", hm(avail)) } else { String::new() },
                    if avail > 0 { (mins as f32 / avail as f32).min(1.2) } else { 0.0 },
                )
            };
            rows.push(PlDayVM {
                key: ss(&key),
                wd: ss(if d == today { "OGGI" } else { WD[wdk] }),
                n: ss(d.day().to_string()),
                chips: model(self.chips_of(&p)),
                time: ss(if exam.is_some() { exam.clone().unwrap_or_default() } else { hm(mins) }),
                sub: ss(sub),
                frac,
                over: d > today && frac > 1.1,
                today: d == today,
                past: d < today,
                done: d < today && all_done,
                exam: exam.is_some(),
            });
        }
        st.set_pl_week_title(ss(if monday.month() == sunday.month() {
            format!("{} – {} {}", monday.day(), sunday.day(), &MONTHS[sunday.month0() as usize][..3])
        } else {
            format!(
                "{} {} – {} {}",
                monday.day(),
                &MONTHS[monday.month0() as usize][..3],
                sunday.day(),
                &MONTHS[sunday.month0() as usize][..3]
            )
        }));
        st.set_pl_week_sub(ss(if week_q > 0 {
            format!("{} · {week_q} domande", hm(week_min))
        } else {
            String::new()
        }));
        if let Some(m) = sync_model(st.get_pl_days(), rows) {
            st.set_pl_days(m);
        }
        // mese
        let first = {
            let mut y = today.year();
            let mut m = today.month() as i32 + self.sched_month_off;
            while m > 12 {
                m -= 12;
                y += 1;
            }
            while m < 1 {
                m += 12;
                y -= 1;
            }
            NaiveDate::from_ymd_opt(y, m as u32, 1).unwrap_or(today)
        };
        let next_first = (first + Duration::days(32)).with_day(1).unwrap_or(first);
        let grid0 = first - Duration::days(first.weekday().num_days_from_monday() as i64);
        let weeks = ((next_first - grid0).num_days() + 6) / 7;
        let mut month_min = 0u32;
        let maxq = (0..weeks * 7)
            .filter_map(|k| shown.as_ref().map(|s| s.planned(grid0 + Duration::days(k))))
            .max()
            .unwrap_or(0)
            .max(1);
        let mut cells: Vec<PlCellVM> = Vec::new();
        for k in 0..weeks * 7 {
            let d = grid0 + Duration::days(k);
            let inside = d >= first && d < next_first;
            let p = shown.as_ref().and_then(|s| s.day(d)).cloned().unwrap_or_default();
            if inside {
                month_min += minutes_of(&p);
            }
            let mut by: Vec<(i32, u32)> = Vec::new();
            for i in &p.topics {
                let sn = self.subject_n(&i.topic);
                match by.iter_mut().find(|x| x.0 == sn) {
                    Some(x) => x.1 += i.questions,
                    None => by.push((sn, i.questions)),
                }
            }
            if p.sim {
                by.push((-2, maxq));
            }
            let bars: Vec<PlBarVM> = by
                .iter()
                .take(3)
                .map(|(sn, q)| PlBarVM { sn: *sn, frac: (*q as f32 / maxq as f32).clamp(0.15, 1.0) })
                .collect();
            let done = d < today && {
                let tq: u32 = p.topics.iter().map(|i| i.questions).sum();
                let dm = prep_core::plan::done_on(&self.content, &self.history, d);
                tq > 0 && p.topics.iter().all(|i| dm.get(&i.topic).copied().unwrap_or(0) >= i.questions)
            };
            cells.push(PlCellVM {
                key: ss(schedule::day_key(d)),
                day: ss(if inside { d.day().to_string() } else { String::new() }),
                bars: model(if inside { bars } else { vec![] }),
                inside,
                today: d == today,
                exam: inside && exams.iter().any(|(_, e)| *e == d),
                past: d < today,
                done: inside && done,
            });
        }
        st.set_pl_month_title(ss(format!("{} {}", capitalize_it(MONTHS[first.month0() as usize]), first.year())));
        st.set_pl_month_sub(ss(if month_min > 0 { format!("{} previste", hm(month_min)) } else { String::new() }));
        if let Some(m) = sync_model(st.get_pl_cells(), cells) {
            st.set_pl_cells(m);
        }
        // traguardi
        let miles: Vec<PlMileVM> = shown
            .as_ref()
            .map(|s| s.milestones.clone())
            .unwrap_or_default()
            .iter()
            .map(|m| {
                let (val, frac) = match m.kind.as_str() {
                    "subject" => {
                        let cur =
                            self.progress.subjects.iter().find(|x| x.id == m.subject).map(|x| x.mastery).unwrap_or(0.0);
                        (
                            format!("{:.0} → {:.0}%", cur * 100.0, m.target * 100.0),
                            (cur / m.target.max(0.01)).clamp(0.0, 1.0) as f32,
                        )
                    }
                    "coverage" => {
                        let need = m.target.max(1.0) as usize;
                        let mut per: std::collections::HashMap<&str, usize> = Default::default();
                        for (qid, atts) in &self.history.questions {
                            if let Some(q) = self.content.question(qid) {
                                *per.entry(q.topic.as_str()).or_default() += atts.len();
                            }
                        }
                        let all: Vec<&str> = self
                            .progress
                            .subjects
                            .iter()
                            .flat_map(|s| s.units.iter())
                            .flat_map(|u| u.topics.iter())
                            .filter(|t| t.questions > 0)
                            .map(|t| t.id.as_str())
                            .collect();
                        let ok = all.iter().filter(|t| per.get(*t).copied().unwrap_or(0) >= need).count();
                        (format!("{ok}/{}", all.len()), ok as f32 / all.len().max(1) as f32)
                    }
                    "sims" => {
                        let n = self.sessions.iter().filter(|s| s.kind == SessionKind::Exam).count();
                        (format!("{}/{}", n, m.target as usize), (n as f64 / m.target.max(1.0)).min(1.0) as f32)
                    }
                    _ => (String::new(), 0.0),
                };
                PlMileVM { text: ss(&m.text), value: ss(val), frac }
            })
            .collect();
        st.set_pl_miles_title(ss(match exams.first() {
            Some((_, d)) => format!("Traguardi per il {} {}", d.day(), MONTHS[d.month0() as usize]),
            None => "Traguardi".into(),
        }));
        if let Some(m) = sync_model(st.get_pl_miles(), miles) {
            st.set_pl_miles(m);
        }
        // foglio del giorno
        if let (Some(d), Some(s)) = (self.sched_day, self.sched.as_ref()) {
            let p = s.day(d).cloned().unwrap_or_default();
            let wdk = d.weekday().num_days_from_monday() as usize;
            let mins = minutes_of(&p);
            let q: u32 = p.topics.iter().map(|i| i.questions).sum::<u32>() + p.review;
            st.set_pl_d_title(ss(format!("{} {} {}", schedule::WEEKDAYS[wdk], d.day(), MONTHS[d.month0() as usize])));
            // lo stesso tempo a disposizione delle righe della settimana («di 7 h»)
            let avail = Some(s.plan_minutes[wdk]).filter(|m| *m > 0).unwrap_or(usual[wdk]);
            st.set_pl_d_sub(ss(format!(
                "{} previste{} · {q} domande{}",
                hm(mins),
                if avail > 0 { format!(" su {}", hm(avail)) } else { String::new() },
                if p.sim { " · simulazione" } else { "" }
            )));
            let items: Vec<PlItemVM> = p
                .topics
                .iter()
                .map(|i| PlItemVM {
                    topic: ss(&i.topic),
                    name: ss(self.content.topic(&i.topic).map(|t| t.name.as_str()).unwrap_or(&i.topic)),
                    sn: self.subject_n(&i.topic),
                    q: i.questions as i32,
                    why: ss(&i.why),
                })
                .collect();
            if let Some(m) = sync_model(st.get_pl_d_items(), items) {
                st.set_pl_d_items(m);
            }
            st.set_pl_d_review(p.review as i32);
            // giorni su cui spostare: i prossimi 7 a partire da domani (o da oggi)
            let start = today.max(d - Duration::days(3));
            let targets: Vec<PlChipVM> = (0..8)
                .map(|k| start + Duration::days(k))
                .filter(|x| *x != d && !exams.iter().any(|(_, e)| e == x))
                .take(6)
                .map(|x| PlChipVM {
                    sn: 0,
                    n: 0,
                    label: ss(format!(
                        "{} {}",
                        WD[x.weekday().num_days_from_monday() as usize].to_lowercase(),
                        x.day()
                    )),
                })
                .collect();
            let keys: Vec<SharedString> = (0..8)
                .map(|k| start + Duration::days(k))
                .filter(|x| *x != d && !exams.iter().any(|(_, e)| e == x))
                .take(6)
                .map(|x| ss(schedule::day_key(x)))
                .collect();
            st.set_pl_move_labels(model(targets));
            st.set_pl_move_keys(model(keys));
        }
        // il tuo tempo
        let base = self.plan_minutes.or(self.sched.as_ref().map(|s| s.week_minutes)).unwrap_or([0; 7]);
        // «auto»: i minuti su cui il piano è stato calcolato (quelli che servono)
        let eff = shown
            .as_ref()
            .map(|s| s.plan_minutes)
            .filter(|m| m.iter().any(|x| *x > 0))
            .unwrap_or_else(|| schedule::effective_minutes(&base, &usual));
        let mins: Vec<PlMinVM> = (0..7)
            .map(|k| PlMinVM {
                label: ss(&schedule::WEEKDAYS[k][..3]),
                usual: ss(if usual[k] > 0 { format!("di solito {}", hm(usual[k])) } else { "senza storico".into() }),
                value: ss(if base[k] == 5 {
                    "riposo".to_string()
                } else if base[k] == 0 {
                    format!("auto · {}", hm(eff[k]))
                } else {
                    hm(base[k])
                }),
            })
            .collect();
        if let Some(m) = sync_model(st.get_pl_mins(), mins) {
            st.set_pl_mins(m);
        }
        st.set_pl_auto(self.plan_auto.or(self.sched.as_ref().map(|s| s.auto)).unwrap_or(true));
        st.set_pl_sim_days(self.plan_sim.or(self.sched.as_ref().map(|s| s.sim_days)).unwrap_or(3) as i32);
        st.set_pl_can_prev(if st.get_goals_view() == 2 { self.sched_month_off > -1 } else { self.sched_week_off > -1 });
    }
}

fn capitalize_it(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}
