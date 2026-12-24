//! Il giorno dopo lo study day, al posto dell'avviso di ieri: la squadra in volo sulla strada fatta,
//! uno dietro l'altro in ordine d'arrivo, ognuno fin dove l'hanno portato i suoi chilometri. La
//! scena è di [`prep_px::strada::arrivo`]; foglio e «Continua» sono quelli del podio.

use super::locker::abiti_v;
use super::podium::{hmin, People, PodShow};
use super::sday::{giorno, km};
use super::strada::Via;
use super::*;
use crate::FestaRiga;
use prep_core::podium;
use prep_px::canvas::Frame;
use prep_px::draw::Cache;
use prep_px::sol::Sky;
use prep_px::strada::arrivo::{durata, Arrivo, Come};
use prep_px::strada::{Mezzo, Strada};

pub(super) struct Volo {
    st: Strada,
    chi: Vec<Mezzo>,
    nomi: Vec<String>,
    a: Arrivo,
    cache: Cache,
    scena: Frame,
    pub(super) fr: Frame,
}

impl Volo {
    pub(super) fn new(via: &Via, chi: Vec<Mezzo>, nomi: Vec<String>) -> Volo {
        let mut st = Strada::new(via.tratto.clone(), Sky::Day, super::strada::stagione(Local::now().date_naive()));
        st.negozi = 1;
        let a = Arrivo::new(Come::Vola, &st, chi.clone(), nomi.clone());
        Volo { st, chi, nomi, a, cache: Cache::default(), scena: Frame::new(1, 1), fr: Frame::new(1, 1) }
    }

    pub(super) fn fine() -> f64 {
        durata(Come::Vola)
    }

    /// Un quadro; `copre` = pixel coperti dal foglio, in fondo o a destra: la scena sta nel resto.
    pub(super) fn disegna(&mut self, w: usize, h: usize, copre: f64, t: f64) {
        let copre = copre.max(0.0) as usize;
        let (a, b) = if h > w { (w, h.saturating_sub(copre)) } else { (w.saturating_sub(copre), h) };
        let (a, b) = (a.max(80), b.max(80));
        if (self.scena.w, self.scena.h) != (a, b) {
            // la mappa di sera è fatta su misura: con una misura nuova si rifà
            self.scena = Frame::new(a, b);
            self.a = Arrivo::new(Come::Vola, &self.st, self.chi.clone(), self.nomi.clone());
        }
        self.a.quadro(&mut self.st, &mut self.cache, &mut self.scena, t);
        if (self.fr.w, self.fr.h) != (w, h) {
            self.fr = Frame::new(w, h);
        }
        self.fr.px.fill(0xff1c_1715);
        for y in 0..b.min(h) {
            let n = a.min(w);
            self.fr.px[y * w..y * w + n].copy_from_slice(&self.scena.px[y * a..y * a + n]);
            // dietro al titolo un po' più scuro, che si legga anche fra le nuvole
            if y < 56 {
                let k = 150 + y as u32 * 106 / 56;
                for p in &mut self.fr.px[y * w..y * w + n] {
                    let c = *p;
                    let g = |s: u32| ((c >> s & 255) * k / 256) << s;
                    *p = c & 0xff00_0000 | g(0) | g(8) | g(16);
                }
            }
        }
    }
}

impl Ctrl {
    /// Prova: il volo sulla strada di oggi.
    #[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn volo_prova(&mut self) {
        let oggi = Local::now().date_naive();
        let Some((mut p, via)) = self.podium_people().zip(self.sday_via_di(oggi)) else { return };
        for (i, (_, s)) in p.all.iter_mut().enumerate() {
            let n = [9000, 5200, 4100, 2600, 1200, 300, 0][i.min(6)];
            let day = super::sday::chiave(oggi);
            s.hist = Some(prep_core::group::Hist { day, secs: vec![0, n], pts: vec![0, n * 2], ..Default::default() });
        }
        if let Some(s) = self.sday_volo(&p, via, oggi - chrono::Duration::days(1), oggi) {
            self.podium_queue.push_back((podium::Kind::Day, s));
            self.podium_next();
        }
    }

    /// Lo spettacolo per ieri, che era lo study day della squadra, sulla sua strada.
    pub(super) fn sday_volo(
        &self,
        people: &People,
        via: Rc<Via>,
        ieri: NaiveDate,
        today: NaiveDate,
    ) -> Option<PodShow> {
        let v = podium::in_race(podium::standings(people.all.iter().map(|(i, s)| (i.as_str(), s)), today, ieri, ieri));
        let mut v: Vec<_> = v.into_iter().map(|p| (via.fatti(p.pts), p)).collect();
        if v.is_empty() {
            return None;
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        // più di otto mezzi in fila non ci stanno: gli altri restano nell'elenco
        let l = f64::from(via.tract.m);
        let nome = |id: &str, n: &str| if id == people.me { "Tu".to_string() } else { n.to_string() };
        let viaggi = |m: f64| (m / l).floor() as u32;
        let chi = v.iter().take(8).map(|(m, p)| Mezzo {
            skin: prep_px::draw::skin_id(&p.status.skin),
            c: p.status.color & 0xff_ffff,
            v: abiti_v(&p.status.abiti),
            m: *m,
            me: p.id == people.me,
            ..Default::default()
        });
        let nomi = v.iter().take(8).map(|(m, p)| {
            let n = nome(p.id, &p.status.name);
            match viaggi(*m) {
                0 | 1 => n,
                k => format!("{n} · {k} viaggi"),
            }
        });
        let righe = v.iter().enumerate().map(|(i, (m, p))| FestaRiga {
            rank: ss(format!("{}°", i + 1)),
            name: ss(nome(p.id, &p.status.name)),
            line: ss(format!("{} · {}", km(*m), hmin(p.secs))),
            sub: ss(""),
            me: p.id == people.me,
            at: 1.0 + 0.25 * i as f32,
        });
        let arrivati = v.first().is_some_and(|p| p.0 >= l);
        Some(PodShow::Volo {
            title: format!("STUDY DAY DI {}", giorno(ieri).to_uppercase()),
            head: if arrivati { "Siete arrivati" } else { "Fin qui, insieme" }.into(),
            rows: super::podium::cap_rows(righe.collect(), |r| r.me),
            via,
            chi: chi.collect(),
            nomi: nomi.collect(),
        })
    }
}
